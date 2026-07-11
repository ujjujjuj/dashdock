fn on_load(ctx) {
    ctx.set("title", "Clock");
    let label = ctx.config("label");
    if label != () {
        ctx.set("label", label);
    } else {
        ctx.set("label", "");
    }
    ctx.set("date", "");
    ctx.set("time", "--:--:--");
    ctx
}

fn on_tick(ctx) {
    if !ctx.time_synced() {
        ctx.set("date", "Syncing time...");
        ctx.set("time", "--:--:--");
        ctx.set("period", "");
        ctx.set("second_progress", 0);
        return ctx;
    }

    let h = ctx.local_hour();
    let m = ctx.local_minute();
    let s = ctx.local_second();

    let hs = if h < 10 { "0" + h } else { "" + h };
    let ms = if m < 10 { "0" + m } else { "" + m };
    let ss = if s < 10 { "0" + s } else { "" + s };

    ctx.set("time", hs + ":" + ms + ":" + ss);
    ctx.set("date", ctx.date_line());

    let h12 = h % 12;
    let ampm = if h < 12 { "AM" } else { "PM" };
    let h12s = if h12 == 0 { "12" } else if h12 < 10 { "0" + h12 } else { "" + h12 };
    ctx.set("period", h12s + " " + ampm);

    ctx.set("second_progress", (s * 100) / 59);
    ctx
}
