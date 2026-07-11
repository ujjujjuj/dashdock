fn on_load(ctx) {
    ctx.set("title", "Analog");
    let label = ctx.config("label");
    if label != () {
        ctx.set("label", label);
    } else {
        ctx.set("label", "");
    }
    ctx.set("date", "");
    ctx
}

fn on_tick(ctx) {
    if !ctx.time_synced() {
        ctx.set("date", "Syncing time...");
        ctx.set("hour", 0);
        ctx.set("minute", 0);
        ctx.set("second", 0);
        ctx.set("digital", "--:--:--");
        return ctx;
    }

    let h = ctx.local_hour();
    let m = ctx.local_minute();
    let s = ctx.local_second();

    ctx.set("hour", h);
    ctx.set("minute", m);
    ctx.set("second", s);
    ctx.set("date", ctx.date_line());

    let hs = if h < 10 { "0" + h } else { "" + h };
    let ms = if m < 10 { "0" + m } else { "" + m };
    let ss = if s < 10 { "0" + s } else { "" + s };
    ctx.set("digital", hs + ":" + ms + ":" + ss);

    ctx
}
