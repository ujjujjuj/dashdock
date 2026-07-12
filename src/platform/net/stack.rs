//! smoltcp TCP/IP + blocking HTTP GET for Rhai `ctx.http_get`.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use core::cell::RefCell;

use critical_section::Mutex;
use esp_hal::time::{Duration, Instant};
use esp_radio::wifi::WifiDevice;
use heapless::Vec as HVec;
use managed::ManagedSlice;
use smoltcp::config::DNS_MAX_SERVER_COUNT;
use smoltcp::iface::{Config, Interface, SocketSet, SocketStorage};
use smoltcp::socket::dns::{self, DnsQuery, GetQueryResultError, StartQueryError};
use smoltcp::socket::tcp::SocketBuffer;
use smoltcp::socket::{dhcpv4, tcp};
use smoltcp::wire::{
    DnsQueryType, EthernetAddress, HardwareAddress, IpAddress, IpCidr, IpEndpoint, Ipv4Address,
    Ipv4Cidr,
};

use crate::platform::alloc_policy::PsramBuffer;

use super::wifi::{net_state_mut, LinkState, WifiManager};

const SOCKET_SLOTS: usize = 6;
const DNS_QUERY_SLOTS: usize = 2;
const HTTP_BODY_MAX: usize = 2048;
const HTTP_RESPONSE_MAX: usize = HTTP_BODY_MAX + 512;
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
const DHCP_TIMEOUT: Duration = Duration::from_secs(25);
const LOCAL_TCP_PORT: u16 = 49152;

static STACK: Mutex<RefCell<Option<NetworkStack>>> = Mutex::new(RefCell::new(None));

struct NetworkStack {
    device: WifiDevice<'static>,
    iface: Interface,
    socket_storage: [SocketStorage<'static>; SOCKET_SLOTS],
    dhcp_handle: Option<smoltcp::iface::SocketHandle>,
    dns_handle: Option<smoltcp::iface::SocketHandle>,
    dns_queries: [Option<DnsQuery>; DNS_QUERY_SLOTS],
    tcp_rx: [u8; 1536],
    tcp_tx: [u8; 512],
    hub_handle: Option<smoltcp::iface::SocketHandle>,
    hub_rx: [u8; 2048],
    hub_tx: [u8; 512],
    hub_headers_done: bool,
    hub_pending: [u8; 512],
    hub_pending_len: usize,
    dns_servers: HVec<IpAddress, DNS_MAX_SERVER_COUNT>,
}

#[derive(Clone, Debug)]
pub struct HttpResponse {
    pub status: i32,
    pub body: String,
    pub error: String,
    /// UTC unix seconds parsed from the HTTP `Date` response header, if present.
    pub date_unix: Option<i64>,
}

impl HttpResponse {
    pub fn ok(status: i32, body: String, date_unix: Option<i64>) -> Self {
        Self {
            status,
            body,
            error: String::new(),
            date_unix,
        }
    }

    pub fn err(message: &str) -> Self {
        Self {
            status: 0,
            body: String::new(),
            error: String::from(message),
            date_unix: None,
        }
    }

    pub fn to_rhai_map(&self) -> rhai::Map {
        let mut map = rhai::Map::new();
        map.insert("status".into(), rhai::Dynamic::from(self.status));
        map.insert("body".into(), rhai::Dynamic::from(self.body.clone()));
        // Omit empty error so Rhai scripts can use `if resp["error"] != ()`.
        if !self.error.is_empty() {
            map.insert("error".into(), rhai::Dynamic::from(self.error.clone()));
        }
        map
    }
}

fn smoltcp_now() -> smoltcp::time::Instant {
    smoltcp::time::Instant::from_micros(
        esp_hal::time::Instant::now()
            .duration_since_epoch()
            .as_micros() as i64,
    )
}

fn create_interface(device: &mut WifiDevice<'_>) -> Interface {
    Interface::new(
        Config::new(HardwareAddress::Ethernet(EthernetAddress::from_bytes(
            &device.mac_address(),
        ))),
        device,
        smoltcp_now(),
    )
}

fn default_dns_servers() -> HVec<IpAddress, DNS_MAX_SERVER_COUNT> {
    let mut servers = HVec::new();
    let _ = servers.push(IpAddress::Ipv4(Ipv4Address::new(8, 8, 8, 8)));
    servers
}

fn stack_ptr_mut() -> Option<*mut NetworkStack> {
    critical_section::with(|cs| {
        STACK
            .borrow_ref_mut(cs)
            .as_mut()
            .map(|stack| stack as *mut _)
    })
}

fn apply_dhcp_config(
    iface: &mut Interface,
    dns_servers: &mut HVec<IpAddress, DNS_MAX_SERVER_COUNT>,
    dns_handle: Option<smoltcp::iface::SocketHandle>,
    sockets: &mut SocketSet<'_>,
    address: Ipv4Cidr,
    router: Option<Ipv4Address>,
) -> Option<String> {
    iface.update_ip_addrs(|addrs| {
        addrs.clear();
        let _ = addrs.push(IpCidr::Ipv4(address));
    });

    if let Some(router) = router {
        let _ = iface.routes_mut().add_default_ipv4_route(router);
    } else {
        iface.routes_mut().remove_default_ipv4_route();
    }

    if let Some(handle) = dns_handle {
        let servers = if dns_servers.is_empty() {
            default_dns_servers()
        } else {
            dns_servers.clone()
        };
        sockets
            .get_mut::<dns::Socket>(handle)
            .update_servers(servers.as_slice());
    }

    Some(alloc::format!("{}", address.address()))
}

pub fn is_active() -> bool {
    critical_section::with(|cs| STACK.borrow_ref(cs).is_some())
}

pub fn activate(wifi: &mut WifiManager<'static>) -> Result<(), &'static str> {
    if is_active() {
        return Ok(());
    }

    let mut device = wifi.take_device().ok_or("wifi device unavailable")?;
    let iface = create_interface(&mut device);

    critical_section::with(|cs| {
        *STACK.borrow_ref_mut(cs) = Some(NetworkStack {
            device,
            iface,
            socket_storage: [SocketStorage::EMPTY; SOCKET_SLOTS],
            dhcp_handle: None,
            dns_handle: None,
            dns_queries: [const { None::<DnsQuery> }; DNS_QUERY_SLOTS],
            tcp_rx: [0; 1536],
            tcp_tx: [0; 512],
            hub_handle: None,
            hub_rx: [0; 2048],
            hub_tx: [0; 512],
            hub_headers_done: false,
            hub_pending: [0; 512],
            hub_pending_len: 0,
            dns_servers: default_dns_servers(),
        });
    });

    // SAFETY: stack lives in static storage; single executor thread.
    let stack = stack_ptr_mut().ok_or("network stack init failed")?;
    unsafe {
        let stack = &mut *stack;
        let mut sockets = SocketSet::new(&mut stack.socket_storage[..]);
        let dhcp_handle = sockets.add(dhcpv4::Socket::new());
        let dns_handle = sockets.add(dns::Socket::new(
            default_dns_servers().as_slice(),
            &mut stack.dns_queries[..],
        ));
        stack.dhcp_handle = Some(dhcp_handle);
        stack.dns_handle = Some(dns_handle);
    }

    log::info!("network stack: DHCP started");
    Ok(())
}

pub fn deactivate(wifi: &mut WifiManager<'static>) {
    let device =
        critical_section::with(|cs| STACK.borrow_ref_mut(cs).take().map(|stack| stack.device));
    if let Some(device) = device {
        wifi.restore_device(device);
        log::info!("network stack: deactivated");
    }
}

pub fn poll() {
    let mut ip_line = None;
    let Some(stack) = stack_ptr_mut() else {
        return;
    };

    // SAFETY: single executor thread, stack in static storage.
    unsafe {
        let stack = &mut *stack;
        let mut sockets = SocketSet::new(&mut stack.socket_storage[..]);
        stack
            .iface
            .poll(smoltcp_now(), &mut stack.device, &mut sockets);

        enum DhcpPoll {
            Configured(
                Ipv4Cidr,
                Option<Ipv4Address>,
                HVec<IpAddress, DNS_MAX_SERVER_COUNT>,
            ),
            Deconfigured,
            Idle,
        }

        let dhcp_poll = stack
            .dhcp_handle
            .map(
                |handle| match sockets.get_mut::<dhcpv4::Socket>(handle).poll() {
                    Some(dhcpv4::Event::Configured(config)) => {
                        let mut dns = HVec::new();
                        for server in config.dns_servers.iter() {
                            let _ = dns.push(IpAddress::Ipv4(*server));
                        }
                        DhcpPoll::Configured(config.address, config.router, dns)
                    }
                    Some(dhcpv4::Event::Deconfigured) => DhcpPoll::Deconfigured,
                    None => DhcpPoll::Idle,
                },
            )
            .unwrap_or(DhcpPoll::Idle);

        match dhcp_poll {
            DhcpPoll::Configured(address, router, dns) => {
                stack.dns_servers = dns;
                ip_line = apply_dhcp_config(
                    &mut stack.iface,
                    &mut stack.dns_servers,
                    stack.dns_handle,
                    &mut sockets,
                    address,
                    router,
                );
            }
            DhcpPoll::Deconfigured => {
                stack.iface.update_ip_addrs(|addrs| addrs.clear());
                stack.iface.routes_mut().remove_default_ipv4_route();
                stack.dns_servers = default_dns_servers();
            }
            DhcpPoll::Idle => {}
        }
    }

    if let Some(ip) = ip_line {
        log::info!("network stack: IP {}", ip);
        net_state_mut(|state| {
            state.ip = ip;
            if state.link == LinkState::Connecting {
                state.link = LinkState::Connected;
            }
        });
    }
}

fn wait_for_ip(deadline: Instant) -> Result<(), &'static str> {
    while Instant::now() < deadline {
        poll();
        let ready = stack_ptr_mut()
            .map(|stack| unsafe { (*stack).iface.ipv4_addr().is_some() })
            .unwrap_or(false);
        if ready {
            return Ok(());
        }
        embassy_time::block_for(embassy_time::Duration::from_millis(50));
    }
    Err("dhcp timeout")
}

fn parse_ipv4(host: &str) -> Option<Ipv4Address> {
    let mut parts = host.split('.');
    let a: u8 = parts.next()?.parse().ok()?;
    let b: u8 = parts.next()?.parse().ok()?;
    let c: u8 = parts.next()?.parse().ok()?;
    let d: u8 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(Ipv4Address::new(a, b, c, d))
}

struct ParsedUrl {
    host: String,
    port: u16,
    path: String,
}

fn parse_http_url(url: &str) -> Result<ParsedUrl, &'static str> {
    let rest = url
        .strip_prefix("http://")
        .ok_or("only http:// supported")?;
    let (authority, path) = match rest.split_once('/') {
        Some((auth, p)) => (auth, alloc::format!("/{}", p)),
        None => (rest, String::from("/")),
    };
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => {
            let port: u16 = p.parse().map_err(|_| "bad port")?;
            (String::from(h), port)
        }
        None => (String::from(authority), 80),
    };
    if host.is_empty() {
        return Err("missing host");
    }
    Ok(ParsedUrl { host, port, path })
}

fn resolve_host(host: &str, deadline: Instant) -> Result<IpAddress, &'static str> {
    if let Some(v4) = parse_ipv4(host) {
        return Ok(IpAddress::Ipv4(v4));
    }

    let Some(stack) = stack_ptr_mut() else {
        return Err("network stack inactive");
    };

    // SAFETY: single executor thread, stack in static storage.
    unsafe {
        let stack = &mut *stack;
        let mut sockets = SocketSet::new(&mut stack.socket_storage[..]);
        let dns_handle = stack.dns_handle.ok_or("dns socket missing")?;

        let query_handle = {
            let cx = stack.iface.context();
            match sockets
                .get_mut::<dns::Socket>(dns_handle)
                .start_query(cx, host, DnsQueryType::A)
            {
                Ok(handle) => handle,
                Err(StartQueryError::InvalidName) | Err(StartQueryError::NameTooLong) => {
                    return Err("invalid hostname");
                }
                Err(StartQueryError::NoFreeSlot) => return Err("dns busy"),
            }
        };

        loop {
            if Instant::now() >= deadline {
                return Err("dns timeout");
            }
            stack
                .iface
                .poll(smoltcp_now(), &mut stack.device, &mut sockets);
            let dns_socket = sockets.get_mut::<dns::Socket>(dns_handle);
            match dns_socket.get_query_result(query_handle) {
                Ok(addrs) => {
                    return addrs
                        .iter()
                        .find(|a| matches!(a, IpAddress::Ipv4(_)))
                        .copied()
                        .ok_or("no ipv4 in dns response");
                }
                Err(GetQueryResultError::Pending) => {}
                Err(GetQueryResultError::Failed) => return Err("dns failed"),
            }
            embassy_time::block_for(embassy_time::Duration::from_millis(20));
        }
    }
}

pub fn http_get(url: &str) -> HttpResponse {
    if !is_active() {
        log::warn!("http_get: inactive — {}", url);
        return HttpResponse::err("network stack inactive");
    }

    log::info!("http_get: start {}", url);
    let parsed = match parse_http_url(url) {
        Ok(p) => p,
        Err(e) => {
            log::warn!("http_get: bad url {} — {}", url, e);
            return HttpResponse::err(e);
        }
    };

    let op_start = Instant::now();
    if let Err(e) = wait_for_ip(op_start + DHCP_TIMEOUT) {
        log::warn!("http_get: {}", e);
        return HttpResponse::err(e);
    }

    let deadline = op_start + HTTP_TIMEOUT;
    let ip = match resolve_host(&parsed.host, deadline) {
        Ok(ip) => ip,
        Err(e) => {
            log::warn!("http_get: {} ({})", e, parsed.host);
            return HttpResponse::err(e);
        }
    };

    let remote = IpEndpoint::new(ip, parsed.port);
    let request = alloc::format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: dashdock/1.0\r\nConnection: close\r\n\r\n",
        parsed.path,
        parsed.host
    );

    let Some(stack) = stack_ptr_mut() else {
        return HttpResponse::err("network stack inactive");
    };

    // SAFETY: single executor thread, stack in static storage.
    unsafe {
        let stack = &mut *stack;
        let mut sockets = SocketSet::new(&mut stack.socket_storage[..]);

        let tcp_handle = sockets.add(tcp::Socket::new(
            SocketBuffer::new(ManagedSlice::from(&mut stack.tcp_rx[..])),
            SocketBuffer::new(ManagedSlice::from(&mut stack.tcp_tx[..])),
        ));

        {
            let cx = stack.iface.context();
            let socket = sockets.get_mut::<tcp::Socket>(tcp_handle);
            if socket.connect(cx, remote, LOCAL_TCP_PORT).is_err() {
                sockets.remove(tcp_handle);
                log::warn!("http_get: tcp connect failed");
                return HttpResponse::err("tcp connect failed");
            }
        }

        let mut sent = false;
        let Some(mut response) = PsramBuffer::new_zeroed(HTTP_RESPONSE_MAX) else {
            sockets.remove(tcp_handle);
            return HttpResponse::err("http PSRAM allocation failed");
        };
        let mut response_len = 0usize;

        while Instant::now() < deadline {
            stack
                .iface
                .poll(smoltcp_now(), &mut stack.device, &mut sockets);
            let socket = sockets.get_mut::<tcp::Socket>(tcp_handle);

            if !sent && socket.may_send() {
                if socket.send_slice(request.as_bytes()).is_ok() {
                    sent = true;
                }
            }

            if socket.may_recv() {
                let mut chunk = [0u8; 512];
                loop {
                    match socket.recv_slice(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            let remaining = HTTP_RESPONSE_MAX.saturating_sub(response_len);
                            let copy_len = n.min(remaining);
                            response.as_mut_slice()[response_len..response_len + copy_len]
                                .copy_from_slice(&chunk[..copy_len]);
                            response_len += copy_len;
                        }
                        Err(_) => break,
                    }
                }
            }

            if socket.state() == tcp::State::Closed {
                break;
            }
            if sent && socket.state() == tcp::State::CloseWait {
                break;
            }
        }

        sockets.remove(tcp_handle);

        if response_len == 0 {
            log::warn!(
                "http_get: empty response from {} ({} ms)",
                parsed.host,
                op_start.elapsed().as_millis()
            );
            return HttpResponse::err("empty response");
        }

        let result = parse_http_response(&response.as_slice()[..response_len]);
        log::info!(
            "http_get: {} -> status {} body {} B ({} ms)",
            parsed.host,
            result.status,
            result.body.len(),
            op_start.elapsed().as_millis()
        );
        result
    }
}

fn parse_http_response(raw: &[u8]) -> HttpResponse {
    let text = match core::str::from_utf8(raw) {
        Ok(s) => s,
        Err(_) => return HttpResponse::err("non-utf8 response"),
    };

    let mut lines = text.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let status = status_line
        .strip_prefix("HTTP/1.")
        .and_then(|rest| rest.split_whitespace().nth(1))
        .and_then(|code| code.parse::<i32>().ok())
        .unwrap_or(0);

    let body = if let Some(pos) = text.find("\r\n\r\n") {
        text[pos + 4..].to_string()
    } else {
        String::new()
    };

    let body = if body.len() > HTTP_BODY_MAX {
        body[..HTTP_BODY_MAX].to_string()
    } else {
        body
    };

    if status == 0 {
        HttpResponse::err("bad http status line")
    } else {
        HttpResponse::ok(status, body, parse_date_header(text))
    }
}

fn parse_date_header(raw: &str) -> Option<i64> {
    for line in raw.split("\r\n") {
        let Some(rest) = line.strip_prefix("Date: ").or_else(|| {
            if line.len() > 6 && line[..6].eq_ignore_ascii_case("date: ") {
                Some(&line[6..])
            } else {
                None
            }
        }) else {
            continue;
        };
        if let Some(unix) = parse_http_date(rest.trim()) {
            return Some(unix);
        }
    }
    None
}

/// `Sat, 11 Jul 2026 18:02:07 GMT` → UTC unix seconds.
fn parse_http_date(s: &str) -> Option<i64> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() < 5 {
        return None;
    }
    let day: i32 = parts[1].trim_end_matches(',').parse().ok()?;
    let month = http_month(parts[2])?;
    let year: i32 = parts[3].parse().ok()?;
    let mut hms = parts[4].split(':');
    let hour: i32 = hms.next()?.parse().ok()?;
    let minute: i32 = hms.next()?.parse().ok()?;
    let second: i32 = hms.next()?.parse().ok()?;
    let days = days_from_civil(year, month, day);
    Some(days as i64 * 86_400 + hour as i64 * 3600 + minute as i64 * 60 + second as i64)
}

fn http_month(name: &str) -> Option<i32> {
    Some(match name {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    })
}

fn days_from_civil(year: i32, month: i32, day: i32) -> i32 {
    let mut y = year;
    let m = month;
    y -= if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn device_id() -> Option<String> {
    let stack = stack_ptr_mut()?;
    // SAFETY: single executor thread, stack in static storage.
    unsafe {
        let mac = (*stack).device.mac_address();
        Some(alloc::format!(
            "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
        ))
    }
}

pub fn http_post(url: &str, body: &str) -> HttpResponse {
    http_post_with_type(url, body, "application/json")
}

pub fn http_post_with_type(url: &str, body: &str, content_type: &str) -> HttpResponse {
    if !is_active() {
        return HttpResponse::err("network stack inactive");
    }

    let parsed = match parse_http_url(url) {
        Ok(p) => p,
        Err(e) => return HttpResponse::err(e),
    };

    let op_start = Instant::now();
    if let Err(e) = wait_for_ip(op_start + DHCP_TIMEOUT) {
        return HttpResponse::err(e);
    }

    let deadline = op_start + HTTP_TIMEOUT;
    let ip = match resolve_host(&parsed.host, deadline) {
        Ok(ip) => ip,
        Err(e) => return HttpResponse::err(e),
    };

    let request = alloc::format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: dashdock/1.0\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        parsed.path,
        parsed.host,
        content_type,
        body.len(),
        body
    );

    tcp_exchange(&parsed.host, ip, parsed.port, &request, deadline)
}

fn tcp_exchange(
    host: &str,
    ip: IpAddress,
    port: u16,
    request: &str,
    deadline: Instant,
) -> HttpResponse {
    let remote = IpEndpoint::new(ip, port);
    let Some(stack) = stack_ptr_mut() else {
        return HttpResponse::err("network stack inactive");
    };

    unsafe {
        let stack = &mut *stack;
        let mut sockets = SocketSet::new(&mut stack.socket_storage[..]);
        let tcp_handle = sockets.add(tcp::Socket::new(
            SocketBuffer::new(ManagedSlice::from(&mut stack.tcp_rx[..])),
            SocketBuffer::new(ManagedSlice::from(&mut stack.tcp_tx[..])),
        ));

        {
            let cx = stack.iface.context();
            let socket = sockets.get_mut::<tcp::Socket>(tcp_handle);
            if socket.connect(cx, remote, LOCAL_TCP_PORT).is_err() {
                sockets.remove(tcp_handle);
                return HttpResponse::err("tcp connect failed");
            }
        }

        let mut sent = false;
        let Some(mut response) = PsramBuffer::new_zeroed(HTTP_RESPONSE_MAX) else {
            sockets.remove(tcp_handle);
            return HttpResponse::err("http PSRAM allocation failed");
        };
        let mut response_len = 0usize;

        while Instant::now() < deadline {
            stack
                .iface
                .poll(smoltcp_now(), &mut stack.device, &mut sockets);
            let socket = sockets.get_mut::<tcp::Socket>(tcp_handle);

            if !sent && socket.may_send() {
                if socket.send_slice(request.as_bytes()).is_ok() {
                    sent = true;
                }
            }

            if socket.may_recv() {
                let mut chunk = [0u8; 512];
                loop {
                    match socket.recv_slice(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            let remaining = HTTP_RESPONSE_MAX.saturating_sub(response_len);
                            let copy_len = n.min(remaining);
                            response.as_mut_slice()[response_len..response_len + copy_len]
                                .copy_from_slice(&chunk[..copy_len]);
                            response_len += copy_len;
                        }
                        Err(_) => break,
                    }
                }
            }

            if socket.state() == tcp::State::Closed {
                break;
            }
            if sent && socket.state() == tcp::State::CloseWait {
                break;
            }
        }

        sockets.remove(tcp_handle);

        if response_len == 0 {
            let _ = host;
            return HttpResponse::err("empty response");
        }

        parse_http_response(&response.as_slice()[..response_len])
    }
}

pub fn hub_disconnect() {
    let Some(stack) = stack_ptr_mut() else {
        return;
    };
    unsafe {
        let stack = &mut *stack;
        if let Some(handle) = stack.hub_handle.take() {
            let mut sockets = SocketSet::new(&mut stack.socket_storage[..]);
            sockets.remove(handle);
        }
        stack.hub_headers_done = false;
        stack.hub_pending_len = 0;
    }
}

pub fn hub_is_connected() -> bool {
    stack_ptr_mut()
        .map(|stack| unsafe { (*stack).hub_handle.is_some() })
        .unwrap_or(false)
}

/// Poll the hub TCP socket; returns false and tears down if closed.
pub fn hub_socket_open() -> bool {
    let Some(stack) = stack_ptr_mut() else {
        return false;
    };
    unsafe {
        let stack = &mut *stack;
        let handle = match stack.hub_handle {
            Some(h) => h,
            None => return false,
        };
        let mut sockets = SocketSet::new(&mut stack.socket_storage[..]);
        stack
            .iface
            .poll(smoltcp_now(), &mut stack.device, &mut sockets);
        let socket = sockets.get_mut::<tcp::Socket>(handle);
        let dead = matches!(
            socket.state(),
            tcp::State::Closed | tcp::State::CloseWait
        );
        if dead {
            stack.hub_handle = None;
            stack.hub_headers_done = false;
            stack.hub_pending_len = 0;
            sockets.remove(handle);
            false
        } else {
            true
        }
    }
}

pub fn hub_connect(host: &str, port: u16, path: &str) -> Result<(), &'static str> {
    if !is_active() {
        return Err("network stack inactive");
    }

    hub_disconnect();

    let op_start = Instant::now();
    wait_for_ip(op_start + DHCP_TIMEOUT)?;
    let deadline = op_start + HTTP_TIMEOUT;
    let ip = resolve_host(host, deadline)?;

    let request = alloc::format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nAccept: text/event-stream\r\nUser-Agent: dashdock/1.0\r\nConnection: keep-alive\r\nCache-Control: no-cache\r\n\r\n",
        path, host
    );

    let remote = IpEndpoint::new(ip, port);
    let Some(stack) = stack_ptr_mut() else {
        return Err("network stack inactive");
    };

    unsafe {
        let stack = &mut *stack;
        let mut sockets = SocketSet::new(&mut stack.socket_storage[..]);
        let handle = sockets.add(tcp::Socket::new(
            SocketBuffer::new(ManagedSlice::from(&mut stack.hub_rx[..])),
            SocketBuffer::new(ManagedSlice::from(&mut stack.hub_tx[..])),
        ));
        {
            let cx = stack.iface.context();
            let socket = sockets.get_mut::<tcp::Socket>(handle);
            if socket.connect(cx, remote, LOCAL_TCP_PORT).is_err() {
                sockets.remove(handle);
                return Err("hub tcp connect failed");
            }
        }

        let mut sent = false;
        let mut header_buf = [0u8; 1024];
        let mut header_len = 0usize;

        while Instant::now() < deadline {
            stack
                .iface
                .poll(smoltcp_now(), &mut stack.device, &mut sockets);
            let socket = sockets.get_mut::<tcp::Socket>(handle);
            if !sent && socket.may_send() {
                if socket.send_slice(request.as_bytes()).is_ok() {
                    sent = true;
                }
            }
            if sent && socket.may_recv() {
                let mut chunk = [0u8; 256];
                if let Ok(n) = socket.recv_slice(&mut chunk) {
                    let room = header_buf.len().saturating_sub(header_len);
                    let copy = n.min(room);
                    header_buf[header_len..header_len + copy]
                        .copy_from_slice(&chunk[..copy]);
                    header_len += copy;
                    if let Some(pos) = header_buf[..header_len]
                        .windows(4)
                        .position(|w| w == b"\r\n\r\n")
                    {
                        let headers = core::str::from_utf8(&header_buf[..header_len + pos])
                            .unwrap_or("");
                        if !headers.contains(" 200 ") {
                            sockets.remove(handle);
                            return Err("hub handshake not 200");
                        }
                        let body_start = pos + 4;
                        let overflow = header_len.saturating_sub(body_start);
                        if overflow > 0 {
                            let copy = overflow.min(stack.hub_pending.len());
                            stack.hub_pending[..copy].copy_from_slice(
                                &header_buf[body_start..body_start + copy],
                            );
                            stack.hub_pending_len = copy;
                        }
                        stack.hub_handle = Some(handle);
                        stack.hub_headers_done = true;
                        return Ok(());
                    }
                }
            }
            if socket.state() == tcp::State::Closed {
                sockets.remove(handle);
                return Err("hub closed during handshake");
            }
        }
        sockets.remove(handle);
        Err("hub connect timeout")
    }
}

/// Read SSE body bytes from the persistent hub socket (headers already consumed).
pub fn hub_recv(into: &mut [u8]) -> usize {
    let Some(stack) = stack_ptr_mut() else {
        return 0;
    };
    if into.is_empty() {
        return 0;
    }

    unsafe {
        let stack = &mut *stack;
        let mut total = 0usize;

        if stack.hub_pending_len > 0 {
            let copy = stack.hub_pending_len.min(into.len());
            into[..copy].copy_from_slice(&stack.hub_pending[..copy]);
            if copy < stack.hub_pending_len {
                stack.hub_pending.copy_within(copy..stack.hub_pending_len, 0);
            }
            stack.hub_pending_len -= copy;
            total += copy;
            if total >= into.len() {
                return total;
            }
        }

        let handle = match stack.hub_handle {
            Some(h) => h,
            None => return total,
        };
        let mut sockets = SocketSet::new(&mut stack.socket_storage[..]);
        stack
            .iface
            .poll(smoltcp_now(), &mut stack.device, &mut sockets);
        let socket = sockets.get_mut::<tcp::Socket>(handle);

        if socket.state() == tcp::State::Closed {
            stack.hub_handle = None;
            stack.hub_headers_done = false;
            stack.hub_pending_len = 0;
            sockets.remove(handle);
            return total;
        }

        let mut chunk = [0u8; 256];
        while total < into.len() && socket.may_recv() {
            match socket.recv_slice(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    let copy = n.min(into.len() - total);
                    into[total..total + copy].copy_from_slice(&chunk[..copy]);
                    total += copy;
                }
                Err(_) => break,
            }
        }
        total
    }
}
