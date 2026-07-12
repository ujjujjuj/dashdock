fn on_load(ctx) {
    ctx.set("title", "Bangalore");
    ctx.set("condition", "Loading forecast...");
    ctx.set("temp", "--");
    ctx.set("temp_color", "text_primary");
    ctx.set("feels", "");
    ctx.set("humidity", "");
    ctx.set("wind", "");
    ctx.set("status", "");
    ctx.set("status_color", "text_muted");
    ctx
}

/// Iterative pipe-split — recursion overflows the ESP main stack after http_get.
fn field_at(s, n) {
    let rest = s;
    let remaining = n;
    loop {
        if remaining == 0 {
            let sep = rest.index_of("|");
            if sep < 0 {
                return rest;
            }
            return rest[0..sep];
        }
        let sep = rest.index_of("|");
        if sep < 0 {
            return "";
        }
        rest = rest[sep + 1..];
        remaining -= 1;
    }
}

fn temp_color(celsius) {
    let plus = celsius.index_of("+");
    let num_str = if plus < 0 {
        ""
    } else {
        let rest = celsius[plus + 1..];
        let c = rest.index_of("C");
        if c < 0 { rest } else { rest[0..c] }
    };
    let t = if num_str == "" { 25 } else { parse_int(num_str) };
    if t >= 32 {
        return "danger";
    }
    if t >= 28 {
        return "warning";
    }
    if t >= 22 {
        return "text_primary";
    }
    return "accent";
}

fn on_tick(ctx) {
    let url = "http://wttr.in/Bangalore?format=%l|%C|+%t|Feels+%f|%h|%w";
    let resp = ctx.http_get(url);
    let err = resp["error"];
    if err != () {
        ctx.set("title", "Weather");
        ctx.set("condition", "" + err);
        ctx.set("temp", "--");
        ctx.set("temp_color", "danger");
        ctx.set("feels", "");
        ctx.set("humidity", "");
        ctx.set("wind", "");
        ctx.set("status", "network error");
        ctx.set("status_color", "danger");
        return ctx;
    }

    let status = resp["status"];
    if status != 200 {
        ctx.set("title", "Weather");
        ctx.set("condition", "HTTP " + status);
        ctx.set("temp", "--");
        ctx.set("temp_color", "danger");
        ctx.set("status", "request failed");
        ctx.set("status_color", "danger");
        return ctx;
    }

    let body = resp["body"];
    if body == "" {
        ctx.set("title", "Weather");
        ctx.set("condition", "no data");
        ctx.set("temp", "--");
        ctx.set("status", "empty response");
        ctx.set("status_color", "danger");
        return ctx;
    }

    let temp = field_at(body, 2);
    ctx.set("title", field_at(body, 0));
    ctx.set("condition", field_at(body, 1));
    ctx.set("temp", temp);
    ctx.set("temp_color", temp_color(temp));
    ctx.set("feels", field_at(body, 3));
    ctx.set("humidity", "Humidity " + field_at(body, 4));
    ctx.set("wind", "Wind " + field_at(body, 5));
    ctx.set("status", "updated via wttr.in");
    ctx.set("status_color", "text_muted");
    ctx
}
