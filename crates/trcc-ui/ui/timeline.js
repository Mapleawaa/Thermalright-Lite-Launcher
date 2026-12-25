"use strict";

// Decode durations are microseconds. Short GIF delays follow the player convention.
function frameDelay(us) {
    return !Number.isFinite(us) || us < 20000 ? 100 : us / 1000;
}

// Preserve the source clock. If limiting is necessary, sample a uniform
// grid over the loop, coalescing repeated samples of a long-held frame.
function playbackPlan(delays, fps) {
    const original = [];
    let elapsed = 0;
    for (const [index, duration] of delays.entries()) {
        const start = Math.round(elapsed);
        elapsed += duration;
        original.push({ index, start, ms: Math.round(elapsed) - start });
    }
    if (!fps || delays.every((ms) => ms >= 1000 / fps)) return original;
    const count = Math.max(1, Math.floor((elapsed * fps) / 1000 + 1e-8));
    const out = [];
    let index = 0;
    for (let i = 0; i < count; i++) {
        const start = Math.round((i * elapsed) / count);
        const ms = Math.round(((i + 1) * elapsed) / count) - start;
        while (
            index + 1 < original.length &&
            original[index + 1].start <= start
        )
            index++;
        if (out.at(-1)?.index === index) out.at(-1).ms += ms;
        else out.push({ index, start, ms });
    }
    return out;
}

function loopBoundary(plan) {
    if (plan.length <= 2) return plan;
    const n = Math.min(4, Math.floor(plan.length / 2));
    return [...plan.slice(-n), ...plan.slice(0, n)];
}

async function openAnimation(blob, valid, progress) {
    if (!["image/gif", "image/webp", "image/avif"].includes(blob?.type))
        return null;
    if (!window.ImageDecoder) throw Error("请更新 WebView2 以启用动图解码");
    const decoder = new ImageDecoder({
        data: await blob.arrayBuffer(),
        type: blob.type,
        preferAnimation: true,
    });
    let keep = false;
    try {
        await decoder.tracks.ready;
        const track = decoder.tracks.selectedTrack;
        if (!track?.frameCount) throw Error("无法解析动画帧");
        if (track.frameCount === 1) return null;
        if (track.frameCount > 3600) throw Error("动图超过 3600 帧，请先截短");
        const delays = [];
        for (let i = 0; i < track.frameCount; i++) {
            if (!valid()) return null;
            const { image } = await decoder.decode({ frameIndex: i });
            delays.push(frameDelay(image.duration));
            image.close();
            if (i % 32 === 0 && valid()) progress(i + 1, track.frameCount);
        }
        keep = true;
        return {
            decoder,
            delays,
            raw: playbackPlan(delays, 0),
            repeats: track.repetitionCount,
        };
    } finally {
        if (!keep) decoder.close();
    }
}
if (typeof module !== "undefined")
    module.exports = { frameDelay, playbackPlan, loopBoundary };
