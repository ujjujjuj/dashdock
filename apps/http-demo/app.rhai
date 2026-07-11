fn on_load(ctx) {
    ctx.set("title", "HTTP Demo");
    ctx.set("accent", "accent");
    ctx.set("status_line", "loading...");
    ctx.set("status_color", "text_muted");
    ctx.set("body_preview", "");
    ctx.set("body_color", "text_secondary");
    ctx
}

fn on_tick(ctx) {
    let resp = ctx.http_get("http://worldtimeapi.org/api/ip");
    let err = resp["error"];
    if err != () {
        ctx.set("status_line", `error`);
        ctx.set("status_color", "danger");
        ctx.set("body_preview", `${err}`);
        return ctx;
    }

    let status = resp["status"];
    ctx.set("status_line", `HTTP ${status}`);
    ctx.set("status_color", if status == 200 { "success" } else { "warning" });

    let body = resp["body"];
    let preview = if body.len() > 120 { body[0..120] } else { body };
    ctx.set("body_preview", preview);
    ctx
}
