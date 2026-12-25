"use strict";
// Drawing and export share coordinates normalized to the panel.
function draw(canvas, source, p) {
    const ctx = canvas.getContext("2d", { alpha: false });
    const { width: w, height: h } = canvas;
    ctx.save();
    ctx.fillStyle = "#000";
    ctx.fillRect(0, 0, w, h);
    const sw =
        source.videoWidth ||
        source.naturalWidth ||
        source.displayWidth ||
        source.width;
    const sh =
        source.videoHeight ||
        source.naturalHeight ||
        source.displayHeight ||
        source.height;
    const sx = (p.rotation % 180 ? h : w) / sw;
    const sy = (p.rotation % 180 ? w : h) / sh;
    const scale = p.fit === "fill" ? Math.max(sx, sy) : Math.min(sx, sy);
    ctx.translate(w * (0.5 + p.x / 100), h * (0.5 + p.y / 100));
    ctx.scale(p.flipX ? -1 : 1, p.flipY ? -1 : 1);
    ctx.rotate((p.rotation * Math.PI) / 180);
    ctx.scale(p.zoom / 100, p.zoom / 100);
    ctx.scale(
        p.fit === "stretch" ? sx : scale,
        p.fit === "stretch" ? sy : scale,
    );
    ctx.drawImage(source, -sw / 2, -sh / 2, sw, sh);
    ctx.restore();
}
function surface(width, height = 480) {
    return Object.assign(document.createElement("canvas"), { width, height });
}
async function jpeg(c, q) {
    const blob = await new Promise((resolve) =>
        c.toBlob(resolve, "image/jpeg", q / 100),
    );
    if (!blob) throw Error("无法生成 JPEG");
    return new Uint8Array(await blob.arrayBuffer());
}
async function pair(source, p, ms, canvases) {
    const [a, b] = await Promise.all(
        canvases.map((c) => {
            draw(c, source, p);
            return jpeg(c, p.quality);
        }),
    );
    const bytes = new Uint8Array(8 + a.length + b.length);
    const header = new DataView(bytes.buffer);
    header.setUint32(0, Math.max(1, Math.round(ms)), true);
    header.setUint32(4, a.length, true);
    bytes.set(a, 8);
    bytes.set(b, 8 + a.length);
    await window.__TAURI__.core.invoke("append", bytes);
}
function waitMedia(video, event) {
    return new Promise((resolve, reject) => {
        const controller = new AbortController();
        const done = (ok) => {
            clearTimeout(timeout);
            controller.abort();
            if (ok) resolve();
            else reject(Error("视频读取失败，请确认 WebView2 支持该编码"));
        };
        const timeout = setTimeout(() => done(false), 15000);
        video.addEventListener(event, () => done(true), {
            signal: controller.signal,
        });
        video.addEventListener("error", () => done(false), {
            signal: controller.signal,
        });
    });
}
async function seek(video, time) {
    if (Math.abs(video.currentTime - time) < 0.00001 && video.readyState >= 2)
        return;
    const ready = waitMedia(video, "seeked");
    video.currentTime = time;
    await ready;
}
async function encode(source, animation, p, progress) {
    const targets = [surface(640), surface(480)];
    const step = 1000 / p.fps;
    if (source instanceof HTMLVideoElement) {
        source.pause();
        const len = (Math.min(source.duration, p.end) - p.start) * 1000;
        if (!(len > 0 && len <= 120000))
            throw Error("请选择 0 至 120 秒的有效区间");
        const count = Math.ceil(len / step - 1e-7);
        for (let i = 0; i < count; i++) {
            progress(i, count);
            await seek(source, p.start + (i * step) / 1000);
            await pair(
                source,
                p,
                Math.round(Math.min(len, (i + 1) * step)) -
                    Math.round(i * step),
                targets,
            );
        }
    } else if (animation) {
        const plan = playbackPlan(animation.delays, p.fps);
        for (const [i, frame] of plan.entries()) {
            progress(i, plan.length);
            const { image } = await animation.decoder.decode({
                frameIndex: frame.index,
            });
            try {
                await pair(image, p, frame.ms, targets);
            } finally {
                image.close();
            }
        }
    } else {
        await pair(source, p, 1000, targets);
    }
}
