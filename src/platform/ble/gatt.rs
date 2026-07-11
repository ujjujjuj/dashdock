//! TrouBLE GATT server for WiFi provisioning.

use alloc::string::String;
use core::cell::RefCell;

use critical_section::Mutex;
use embassy_futures::join::join;
use embassy_futures::select::select;
use embassy_time::Duration;
use heapless::Vec;
use log::{info, warn};
use serde::Deserialize;
use trouble_host::advertise::{AdvertisementParameters, TxPower};
use trouble_host::prelude::*;

use crate::platform::ble::protocol::{SCAN_TRIGGER, SERVICE_UUID};
use crate::platform::ble::DEVICE_NAME;
use crate::platform::net::slot;
use crate::platform::net::wifi::{net_state_mut, status_json, LinkState};
use crate::platform::storage::slot::with_flash;
use crate::platform::storage::wifi_creds::{self, WifiCredentials};

const CONNECTIONS_MAX: usize = 1;
const L2CAP_CHANNELS_MAX: usize = 2;

static STATUS_RESPONSE: Mutex<RefCell<String>> = Mutex::new(RefCell::new(String::new()));

#[derive(Deserialize)]
struct CredsInput {
    ssid: String,
    password: String,
    #[serde(default)]
    bssid: Option<String>,
}

#[gatt_server]
struct Server {
    provision: ProvisionService,
}

#[gatt_service(uuid = "12345678-1234-5678-1234-56789abcdef0")]
struct ProvisionService {
    #[characteristic(uuid = "12345678-1234-5678-1234-56789abcdef1", write, read)]
    wifi_scan: Vec<u8, 1024>,

    #[characteristic(uuid = "12345678-1234-5678-1234-56789abcdef2", write)]
    wifi_config: Vec<u8, 256>,

    #[characteristic(uuid = "12345678-1234-5678-1234-56789abcdef3", read)]
    net_status: Vec<u8, 256>,
}

pub async fn run_ble_provisioning<C>(controller: C)
where
    C: Controller,
{
    let address = Address::random([0xee, 0x5d, 0x15, 0x00, 0x01, 0xff]);
    info!("BLE address {:?}", address);

    let mut resources: HostResources<DefaultPacketPool, CONNECTIONS_MAX, L2CAP_CHANNELS_MAX> =
        HostResources::new();
    let stack = trouble_host::new(controller, &mut resources).set_random_address(address);
    let Host {
        mut peripheral,
        runner,
        ..
    } = stack.build();

    let server = Server::new_with_config(GapConfig::Peripheral(PeripheralConfig {
        name: DEVICE_NAME,
        appearance: &appearance::power_device::GENERIC_POWER_DEVICE,
    }))
    .unwrap();

    let _ = join(ble_task(runner), async {
        loop {
            match advertise(DEVICE_NAME, &mut peripheral, &server).await {
                Ok(conn) => {
                    let a = gatt_events_task(&server, &conn);
                    let b = async { embassy_time::Timer::after_secs(3600).await };
                    select(a, b).await;
                }
                Err(e) => {
                    warn!("advertise error: {:?}", e);
                    embassy_time::Timer::after_secs(1).await;
                }
            }
        }
    })
    .await;
}

async fn ble_task<C, P>(mut runner: Runner<'_, C, P>)
where
    C: Controller,
    P: PacketPool,
{
    loop {
        if let Err(e) = runner.run().await {
            warn!("ble runner error: {:?}", e);
        }
    }
}

async fn gatt_events_task<'values, 'server, P>(
    server: &Server<'values>,
    conn: &GattConnection<'values, 'server, P>,
) -> Result<(), Error>
where
    P: PacketPool,
{
    let scan_handle = server.provision.wifi_scan.handle;
    let config_handle = server.provision.wifi_config.handle;
    let status_handle = server.provision.net_status.handle;

    let reason = loop {
        match conn.next().await {
            GattConnectionEvent::Disconnected { reason } => break reason,
            GattConnectionEvent::Gatt { event } => {
                let mut reboot_after_reply = false;
                match &event {
                    GattEvent::Read(read_event) => {
                        if read_event.handle() == scan_handle {
                            let json = slot::scan_response();
                            set_scan_value(server, &json);
                        } else if read_event.handle() == status_handle {
                            refresh_status_response();
                            let json =
                                critical_section::with(|cs| STATUS_RESPONSE.borrow_ref(cs).clone());
                            set_status_value(server, &json);
                        }
                    }
                    GattEvent::Write(write_event) => {
                        if write_event.handle() == scan_handle {
                            if write_event.data().first() == Some(&SCAN_TRIGGER) {
                                handle_scan();
                            }
                        } else if write_event.handle() == config_handle {
                            let data = write_event.data();
                            match handle_wifi_config(data) {
                                Ok(()) => reboot_after_reply = true,
                                Err(e) => {
                                    net_state_mut(|s| {
                                        s.link = LinkState::Failed;
                                        s.error = e;
                                    });
                                }
                            }
                        }
                    }
                    _ => {}
                }
                if let Ok(reply) = event.accept() {
                    let _ = reply.send().await;
                }
                if reboot_after_reply {
                    embassy_time::Timer::after_millis(300).await;
                    request_reboot();
                }
            }
            _ => {}
        }
    };
    info!("BLE disconnected: {:?}", reason);
    Ok(())
}

fn set_scan_value(server: &Server<'_>, json: &str) {
    let bytes = json.as_bytes();
    let end = bytes.len().min(1024);
    let mut buf: Vec<u8, 1024> = Vec::new();
    let _ = buf.extend_from_slice(&bytes[..end]);
    if bytes.len() > end {
        warn!(
            "wifi scan json truncated for GATT ({} > {})",
            bytes.len(),
            end
        );
    }
    if let Err(e) = server.set(&server.provision.wifi_scan, &buf) {
        warn!("failed to update wifi_scan characteristic: {:?}", e);
    }
}

fn set_status_value(server: &Server<'_>, json: &str) {
    let mut buf: Vec<u8, 256> = Vec::new();
    if buf.extend_from_slice(json.as_bytes()).is_err() {
        warn!("network status json too large for GATT");
        return;
    }
    if let Err(e) = server.set(&server.provision.net_status, &buf) {
        warn!("failed to update net_status characteristic: {:?}", e);
    }
}

fn refresh_status_response() {
    let json = net_state_mut(|state| {
        let snap = state.snapshot();
        status_json(&snap)
    });
    critical_section::with(|cs| {
        *STATUS_RESPONSE.borrow_ref_mut(cs) = json;
    });
}

fn handle_scan() {
    info!("BLE: WiFi scan requested");
    slot::request_scan();
}

fn request_reboot() -> ! {
    log::info!("rebooting to apply WiFi credentials");
    esp_hal::system::software_reset();
}

fn handle_wifi_config(data: &[u8]) -> Result<(), String> {
    let input: CredsInput =
        serde_json::from_slice(data).map_err(|e| alloc::format!("bad json: {e}"))?;
    if input.ssid.is_empty() {
        return Err(String::from("ssid required"));
    }

    let bssid = input.bssid.as_deref().map(parse_bssid).transpose()?;
    let creds = WifiCredentials {
        ssid: input.ssid,
        password: input.password,
        bssid,
    };

    with_flash(|flash| wifi_creds::save(flash, &creds).map_err(|e| String::from(e)))?;
    info!("BLE: saved WiFi credentials for {}", creds.ssid);
    Ok(())
}

fn parse_bssid(value: &str) -> Result<[u8; 6], String> {
    let mut bytes = [0u8; 6];
    let mut parts = value.split(':');
    for byte in &mut bytes {
        let Some(part) = parts.next() else {
            return Err(String::from("bad bssid"));
        };
        if part.len() != 2 {
            return Err(String::from("bad bssid"));
        }
        *byte = u8::from_str_radix(part, 16).map_err(|_| String::from("bad bssid"))?;
    }
    if parts.next().is_some() {
        return Err(String::from("bad bssid"));
    }
    Ok(bytes)
}

async fn advertise<'values, 'server, C: Controller>(
    name: &'values str,
    peripheral: &mut Peripheral<'values, C, DefaultPacketPool>,
    server: &'server Server<'values>,
) -> Result<GattConnection<'values, 'server, DefaultPacketPool>, BleHostError<C::Error>> {
    let service_bytes = uuid_bytes(SERVICE_UUID);
    let mut advertiser_data = [0u8; 31];
    // Name in the primary adv packet so passive scans find us immediately.
    let adv_len = AdStructure::encode_slice(
        &[
            AdStructure::Flags(LE_GENERAL_DISCOVERABLE | BR_EDR_NOT_SUPPORTED),
            AdStructure::CompleteLocalName(name.as_bytes()),
        ],
        &mut advertiser_data[..],
    )?;
    let mut scan_data = [0u8; 31];
    let scan_len = AdStructure::encode_slice(
        &[AdStructure::ServiceUuids128(&[service_bytes])],
        &mut scan_data[..],
    )?;
    let params = AdvertisementParameters {
        interval_min: Duration::from_millis(20),
        interval_max: Duration::from_millis(40),
        tx_power: TxPower::Plus6dBm,
        ..Default::default()
    };
    let advertiser = peripheral
        .advertise(
            &params,
            Advertisement::ConnectableScannableUndirected {
                adv_data: &advertiser_data[..adv_len],
                scan_data: &scan_data[..scan_len],
            },
        )
        .await?;
    info!("BLE advertising as {}", name);
    let conn = advertiser.accept().await?.with_attribute_server(server)?;
    info!("BLE client connected");
    Ok(conn)
}

fn uuid_bytes(s: &str) -> [u8; 16] {
    let hex: String = s.chars().filter(|c| *c != '-').collect();
    let mut bytes = [0u8; 16];
    for i in 0..16 {
        let pair = &hex[i * 2..i * 2 + 2];
        bytes[i] = u8::from_str_radix(pair, 16).unwrap_or(0);
    }
    bytes
}
