"use strict";
const $ = (id) => document.getElementById(id);
let motion = null,
    details = false,
    endSerial = 0,
    edgeTimer;
function icon(name) {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("class", "ico");
    svg.setAttribute("aria-hidden", "true");
    const use = document.createElementNS(svg.namespaceURI, "use");
    use.setAttribute("href", "vendor/icons.svg#" + name);
    svg.append(use);
    return svg;
}
function button(id, name, label, onlyIcon = false) {
    const b = $(id);
    if (b.dataset.lastIcon === name && b.title === label) return;
    b.dataset.lastIcon = name;
    b.replaceChildren(icon(name));
    if (!onlyIcon) b.append(label);
    b.title = label;
    b.setAttribute("aria-label", label);
}
function favoriteButton() {
    $("star").classList.toggle("favorite", !!asset.favorite);
    button("star", "heart", asset.favorite ? "取消收藏" : "收藏", true);
}
function playbackUI() {
    const paused = motion?.paused ?? source?.paused;
    button("play", paused ? "play" : "pause", paused ? "播放预览" : "暂停预览");
}
function stopMotion() {
    ++endSerial;
    clearTimeout(edgeTimer);
    if (motion) {
        clearTimeout(motion.timer);
        motion.decoder.close();
        motion.frame?.close();
        motion = null;
    }
}
function sequence() {
    return $("scope").value === "raw" ? motion.raw : motion.output;
}
function progressFill(slider) {
    const span = +slider.max - Number(slider.min);
    const ratio = span ? (slider.value - slider.min) / span : 0;
    slider.style.setProperty("--progress", ratio * 100 + "%");
}
function frameLabel() {
    const m = motion,
        f = m.plan[m.pos];
    $("scrub").max = m.plan.length;
    $("scrub").value = m.pos + 1;
    progressFill($("scrub"));
    $("position").textContent = m.pos + 1 + " / " + m.plan.length;
    $("frameInfo").textContent =
        (m.seam ? "接缝" : "原始帧 " + (f.index + 1)) +
        " · " +
        f.ms +
        " ms · " +
        (f.start / 1000).toFixed(2) +
        " s";
    $("raw").textContent =
        $("scope").value === "raw" ? "切换至输出帧" : "切换至原始帧";
    button("seam", "repeat", m.seam ? "退出接缝预览" : "循环预览接缝");
    playbackUI();
}
// Never retain a full sequence of uncompressed frames. Drop late decode
// results after a scrub, source switch, or pause.
async function showFrame(index, deadline = performance.now()) {
    const m = motion;
    if (!m || job) return;
    clearTimeout(m.timer);
    const token = ++m.request;
    const pos = (index + m.plan.length) % m.plan.length;
    const f = m.plan[pos];
    try {
        const { image } = await m.decoder.decode({ frameIndex: f.index });
        if (m !== motion || token !== m.request || job) {
            image.close();
            return;
        }
        m.frame?.close();
        m.frame = image;
        m.pos = pos;
        draw(lcd, image, p);
        frameLabel();
        if (m.paused || m.plan.length === 1) return;
        const next = Math.max(deadline + f.ms, performance.now());
        m.timer = setTimeout(
            () => showFrame(pos + 1, next),
            next - performance.now(),
        );
    } catch (e) {
        if (m === motion && token === m.request) {
            m.paused = true;
            playbackUI();
            note("预览解码失败 · " + e.message);
        }
    }
}
function choosePlan(seam = false, paused = false, index = 0) {
    const m = motion;
    if (!m) return;
    m.paused = paused;
    m.seam = seam;
    m.plan = seam ? loopBoundary(sequence()) : sequence();
    m.pos = index;
    $("play").disabled = m.plan.length === 1;
    showFrame(index);
}
function stepFrame(index) {
    if (!motion) return;
    motion.paused = true;
    showFrame(index);
}
function seconds(ms) {
    return (ms / 1000).toFixed(3).replace(/0+$/, "").replace(/\.$/, "") + " 秒";
}
function describeAsset() {
    if (!source || !details) return;
    const w = source.videoWidth || source.naturalWidth || source.width;
    const h = source.videoHeight || source.naturalHeight || source.height;
    const rows = [
        ["文件名称", asset.name],
        ["原始尺寸", w + " × " + h],
        [
            "文件大小",
            blob
                ? blob.size < 1048576
                    ? (blob.size / 1024).toFixed(1) + " KiB"
                    : (blob.size / 1048576).toFixed(2) + " MiB"
                : "内置素材",
        ],
        ["预览尺寸", lcd.width + " × 480"],
    ];
    $("format").textContent = asset.stock
        ? "内置"
        : asset.name.split(".").pop().toUpperCase();
    $("frameDetails").hidden = !motion;
    if (motion) {
        const duration = motion.raw.at(-1).start + motion.raw.at(-1).ms;
        rows.push(
            ["单次时长", seconds(duration)],
            [
                "平均帧率",
                ((motion.raw.length * 1000) / duration).toFixed(2) + " FPS",
            ],
        );
        $("original").textContent = motion.raw.length;
        $("output").textContent = motion.output.length;
        $("estimate").textContent =
            "上限 " +
            $("fps").value +
            " FPS · 合并 " +
            (motion.raw.length - motion.output.length) +
            " 帧，保留整段时长。";
        endpoints();
    } else if (video()) {
        const len =
            Math.min(source.duration, +$("end").value) - +$("start").value;
        rows.push(
            ["视频时长", seconds(source.duration * 1000)],
            [
                "选段输出",
                len > 0 && len <= 120
                    ? Math.ceil(len * +$("fps").value - 1e-7) + " 帧"
                    : "请检查选段",
            ],
        );
    } else rows.push(["画面类型", "静态图片"], ["输出帧数", "1 帧"]);
    $("metadata").replaceChildren();
    for (const [key, v] of rows) {
        const dt = document.createElement("dt"),
            dd = document.createElement("dd");
        dt.textContent = key;
        dd.textContent = v;
        $("metadata").append(dt, dd);
    }
}
function endpoints() {
    const token = ++endSerial,
        m = motion;
    if (!details || !m) return;
    clearTimeout(edgeTimer);
    const plan = sequence();
    const total = loopBoundary(plan).length;
    $("seamHint").textContent =
        plan.length < 2
            ? "当前只有一帧，可切换至原始帧查看。"
            : "循环播放末尾 " +
              Math.floor(total / 2) +
              " 帧和开头 " +
              Math.ceil(total / 2) +
              " 帧。点击缩略图定位。";
    $("seam").disabled = plan.length < 2;
    edgeTimer = setTimeout(async () => {
        try {
            for (const [id, i] of [
                ["last", plan.length - 1],
                ["first", 0],
            ]) {
                const { image } = await m.decoder.decode({
                    frameIndex: plan[i].index,
                });
                try {
                    if (token !== endSerial || motion !== m || !details) return;
                    const target = $(id).querySelector("canvas");
                    target.width = lcd.width === 640 ? 200 : 150;
                    draw(target, image, p);
                    $(id).querySelector("small").textContent =
                        (id === "first" ? "首帧" : "尾帧") + " · " + (i + 1);
                } finally {
                    image.close();
                }
            }
        } catch (e) {
            if (m === motion && token === endSerial) note(e);
        }
    }, 80);
}
function page(show) {
    details = show;
    $("workspace").classList.remove("focus");
    button("expand", "maximize", "放大预览", true);
    $("detailTab").classList.toggle("selected", show);
    $("editTab").classList.toggle("selected", !show);
    $("editor").hidden = show;
    $("details").hidden = !show;
    $("title").textContent = show ? "素材预览" : "实时预览";
    if (!show && motion) {
        $("scope").value = "output";
        choosePlan();
    }
    describeAsset();
}
$("detailTab").onclick = () => page(true);
$("editTab").onclick = $("back").onclick = () => page(false);
$("scope").onchange = () => {
    choosePlan();
    endpoints();
};
$("raw").onclick = () => {
    $("scope").value = $("scope").value === "raw" ? "output" : "raw";
    $("scope").onchange();
};
$("seam").onclick = () => choosePlan(!motion.seam);
$("first").onclick = () => choosePlan(false, true);
$("last").onclick = () => choosePlan(false, true, sequence().length - 1);
$("prev").onclick = () => stepFrame(motion.pos - 1);
$("next").onclick = () => stepFrame(motion.pos + 1);
$("scrub").oninput = (e) => stepFrame(+e.target.value - 1);
$("fps").onchange = () => {
    if (motion) {
        motion.output = playbackPlan(motion.delays, +$("fps").value);
        $("scope").value = "output";
        choosePlan(false, motion.paused);
    }
    describeAsset();
};
$("expand").onclick = () => {
    const focused = $("workspace").classList.toggle("focus");
    button(
        "expand",
        focused ? "minimize" : "maximize",
        focused ? "还原预览" : "放大预览",
        true,
    );
};
document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && $("workspace").classList.contains("focus"))
        $("expand").click();
});
