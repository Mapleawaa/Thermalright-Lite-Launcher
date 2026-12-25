"use strict";
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const lcd = $("lcd");
for (const el of document.querySelectorAll("[data-icon]"))
    el.prepend(icon(el.dataset.icon));
$("drop").onclick = () => $("import").click();
const defaults = {
    zoom: 100,
    x: 0,
    y: 0,
    rotation: 0,
    flipX: false,
    flipY: false,
    fit: "fill",
    quality: 90,
    fps: 20,
};
const sliders = [
    ["zoom", "缩放", 25, 400],
    ["x", "水平位置", -100, 100],
    ["y", "垂直位置", -100, 100],
    ["quality", "JPEG 质量", 10, 100],
];
const stock = [
    "暮色山湖",
    "极光海岸",
    "日落余晖",
    "蓝调时刻",
    "云海晨光",
    "紫夜星河",
];
const palettes = [
    ["#101c42", "#39557e", "#ff9471", "#ffe897", "#202240"],
    ["#052032", "#086c7f", "#50e7c2", "#f6ffe1", "#092f40"],
    ["#501e4f", "#df5e60", "#ffc170", "#fff4cf", "#361536"],
    ["#080f28", "#1b4775", "#659ad3", "#ecf5ff", "#10162a"],
    ["#69779b", "#d19a9e", "#ffe8c2", "#fffad5", "#373347"],
    ["#1d103c", "#664497", "#e79edd", "#fee4cd", "#180e2a"],
];
let p = { ...defaults },
    asset,
    source,
    blob,
    model,
    filter = 0,
    job = false,
    serial = 0,
    drag,
    previewId,
    libraryKey;
function note(s) {
    $("message").textContent = String(s).slice(0, 100);
}
window.onunhandledrejection = (e) => note(e.reason);
function landscape(index) {
    const c = surface(1280, 960),
        g = c.getContext("2d");
    const [top, mid, low, sun, base] = palettes[index];
    let seed = 738 + index;
    const rand = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    const x = 820 - (index % 3) * 160,
        y = 377 - (index % 2) * 90;
    const fill = (a, b, d, h, color) => {
        g.fillStyle = color;
        g.fillRect(a, b, d, h);
    };
    const sky = g.createLinearGradient(0, 0, 0, 650);
    [top, mid, low].forEach((v, i) => sky.addColorStop(i / 2, v));
    fill(0, 0, 1280, 960, sky);
    for (let i = 0; i < 650; i++)
        fill(
            rand() * 1280,
            rand() * 430,
            1 + rand() * 2,
            1 + rand() * 2,
            "#ffffff80",
        );
    const halo = g.createRadialGradient(x, y, 86, x, y, 380);
    halo.addColorStop(0, low + "90");
    halo.addColorStop(1, low + "00");
    fill(0, 0, 1280, 650, halo);
    g.fillStyle = sun;
    g.beginPath();
    g.arc(x, y, 112, 0, Math.PI * 2);
    g.fill();
    for (let i = 0; i < 30; i++)
        fill(
            rand() * 1280,
            360 + rand() * 135,
            65 + rand() * 190,
            rand() * 5,
            low + "55",
        );
    for (let layer = 0; layer < 6; layer++) {
        const phase = rand() * 7;
        const ridge = (t) =>
            500 +
            layer * 28 -
            ((100 +
                Math.sin(t * 0.013 + phase) * 46 +
                Math.cos(t * 0.033) * 12 +
                Math.sin(t * 0.09) * 4) *
                Math.abs(t - x)) /
                570 -
            (80 * Math.cos(t * 0.009 + phase)) / (1 + layer);
        g.fillStyle = base + ["45", "68", "85", "a9", "d0", "ff"][layer];
        g.beginPath();
        g.moveTo(0, 650);
        for (let t = 0; t <= 1280; t += 2)
            g.lineTo(t, Math.min(647, ridge(t) - rand() * 6));
        g.lineTo(1280, 650);
        g.fill();
        if (layer >= 4)
            for (let t = 0; t < 1280; t += 5) {
                const h = rand() * Math.max(0, Math.abs(t - x) - 300) * 0.14;
                const b = ridge(t) + 4;
                g.beginPath();
                g.moveTo(t - h * 0.18, b);
                g.lineTo(t, b - h);
                g.lineTo(t + h * 0.18, b);
                g.fill();
            }
    }
    g.save();
    g.translate(0, 1300);
    g.scale(1, -1);
    g.drawImage(c, 0, 0, 1280, 650, 0, 0, 1280, 650);
    g.restore();
    fill(0, 650, 1280, 310, top + "52");
    for (let i = 0; i < 3000; i++) {
        const t = rand() * 1280,
            b = rand() * 310;
        fill(
            t,
            650 + b,
            rand() * 58,
            rand() * 3,
            Math.abs(t - x) < rand() * 120
                ? sun + "ad"
                : rand() > 0.5
                  ? base + "65"
                  : low + "40",
        );
    }
    return c;
}
const presets = stock.map((name, i) => ({ id: "s" + i, name, stock: true }));
function kind(a) {
    return /\.mp4$/i.test(a.name) ? 3 : /\.gif$/i.test(a.name) ? 2 : 1;
}
function video() {
    return source instanceof HTMLVideoElement;
}
function paint() {
    cancelAnimationFrame(previewId);
    if (!source || job) return;
    draw(lcd, motion?.frame || source, p);
    if (video() && !source.paused) previewId = requestAnimationFrame(paint);
}
function controls() {
    for (const [key] of sliders) {
        $(key).value = p[key];
        progressFill($(key));
        $(key + "V").value = p[key] + (key === "quality" ? "" : "%");
    }
    $("fps").value = p.fps;
    button("rotation", "rotate-cw", p.rotation + "°");
    for (const key of ["flipX", "flipY"])
        $(key).classList.toggle("selected", p[key]);
    [...$("fit").children].forEach((b, i) =>
        b.classList.toggle("selected", p.fit === ["fill", "fit", "stretch"][i]),
    );
    paint();
    endpoints();
}
async function openSource(a) {
    if (a.stock) return [landscape(+a.id[1]), null];
    const ext = a.name.split(".").pop().toLowerCase();
    const b = new Blob([await invoke("media", { key: a.id, thumb: false })], {
        type:
            ext === "mp4"
                ? "video/mp4"
                : "image/" + (ext === "jpg" ? "jpeg" : ext),
    });
    const url = URL.createObjectURL(b);
    try {
        if (kind(a) === 3) {
            const v = document.createElement("video");
            v.muted = true;
            v.loop = true;
            v.playsInline = true;
            const ready = waitMedia(v, "loadeddata");
            v.src = url;
            await ready;
            return [v, b];
        }
        const img = new Image();
        img.src = url;
        await img.decode();
        return [img, b];
    } catch (e) {
        URL.revokeObjectURL(url);
        throw e;
    }
}
function dispose(s) {
    if (s?.src) {
        s.pause?.();
        URL.revokeObjectURL(s.src);
    }
}
async function select(a, config = {}) {
    if (job || !a) return;
    const token = ++serial;
    $("apply").disabled = true;
    let src, b, animation;
    try {
        [src, b] = await openSource(a);
        if (token !== serial || job) {
            dispose(src);
            return;
        }
        animation = await openAnimation(
            b,
            () => token === serial && !job,
            (i, n) => note("分析动图　" + i + " / " + n),
        );
    } catch (e) {
        dispose(src);
        if (token === serial) {
            note("无法打开素材 · " + (e.message || e));
            $("apply").disabled = !source;
        }
        return;
    }
    if (token !== serial || job) {
        dispose(src);
        animation?.decoder.close();
        return;
    }
    $("apply").disabled = false;
    stopMotion();
    dispose(source);
    $("scope").value = "output";
    note("准备就绪");
    asset = a;
    source = src;
    blob = b;
    p = { ...defaults, ...config };
    $("name").value =
        config.name || a.name.replace(/\.[^.]+$/, "").slice(0, 32);
    $("filename").textContent = a.name;
    $("delete").hidden = $("star").hidden = !!a.stock;
    favoriteButton();
    $("fileIcon").replaceChildren(
        icon(animation || video() ? "film" : "image"),
    );
    $("motion").hidden = !animation;
    if (animation) {
        motion = {
            ...animation,
            request: 0,
            paused: false,
            output: playbackPlan(animation.delays, p.fps),
        };
        choosePlan();
    }
    $("play").hidden = !video() && !motion;
    if (!motion) $("play").disabled = false;
    $("timeline").hidden = !video();
    $("fps").disabled = !video() && !motion;
    if (video()) {
        $("start").value = p.start || 0;
        $("end").value = p.end || Math.min(source.duration, 120);
        source.onplay = () => {
            paint();
            playbackUI();
        };
        source.onpause = playbackUI;
        source.onseeked = paint;
        source.ontimeupdate = () => {
            if (
                !job &&
                source.currentTime >= +$("end").value &&
                +$("end").value > +$("start").value
            )
                source.currentTime = +$("start").value;
        };
        source.currentTime = +$("start").value;
        source.play().catch(playbackUI);
    }
    for (const el of $("library").children)
        el.classList.toggle("selected", el.dataset.key === a.id);
    controls();
    describeAsset();
}
async function thumbnail(a, c) {
    if (a.stock) {
        draw(c, landscape(+a.id[1]), defaults);
        return;
    }
    try {
        const img = await createImageBitmap(
            new Blob([await invoke("media", { key: a.id, thumb: true })]),
        );
        c.getContext("2d").drawImage(img, 0, 0);
        img.close();
    } catch {
        const [s] = await openSource(a);
        draw(c, s, defaults);
        dispose(s);
        await invoke("append", await jpeg(c, 78), {
            headers: { "x-thumbnail": a.id },
        });
    }
}
async function library() {
    const signature = JSON.stringify([model.assets, filter]);
    if (libraryKey === signature) return;
    libraryKey = signature;
    const box = $("library");
    box.replaceChildren();
    $("total").textContent = model.assets.length + presets.length;
    for (const a of [...model.assets, ...presets]) {
        if (filter && (filter === 4 ? !a.favorite : kind(a) !== filter))
            continue;
        const b = document.createElement("button"),
            c = surface(200, 150),
            label = document.createElement("span");
        b.dataset.key = a.id;
        b.title = a.name;
        b.onclick = () => select(a);
        label.textContent = (a.favorite ? "★ " : "") + a.name;
        b.classList.toggle("selected", asset?.id === a.id);
        b.append(c, label, icon("check"));
        if (kind(a) > 1) {
            const type = document.createElement("em");
            type.textContent = kind(a) === 3 ? "MP4" : "GIF";
            b.append(type);
        }
        box.append(b);
        try {
            await thumbnail(a, c);
        } catch {
            label.textContent = "无法预览 · " + a.name;
        }
        if (signature !== libraryKey) return;
    }
    if (!box.children.length) box.textContent = "暂无素材";
}
function find(id) {
    return [...model.assets, ...presets].find((a) => a.id === id);
}
function profile(id) {
    const entry = model.profiles.find((x) => x[0] === id);
    try {
        return entry ? JSON.parse(entry[1]) : null;
    } catch {
        return null;
    }
}
async function refresh() {
    const oldPanel = model?.panel;
    model = await invoke("state");
    $("led").classList.toggle("on", model.running && model.panel.includes("×"));
    $("panel").textContent = model.running ? model.panel : "托盘未启动";
    $("info").textContent = $("panel").textContent;
    $("status").textContent = model.running
        ? model.status.replace(
              /未连接 · no supported screen.*/,
              "等待 USB 设备",
          )
        : "托盘未启动";
    $("restart").disabled = model.running;
    $("boot").checked = model.boot;
    const list = $("profiles");
    list.replaceChildren(new Option("未播放", ""));
    for (const [id] of model.profiles)
        list.add(new Option(profile(id)?.name || "无效方案", id));
    list.value = model.current || "";
    $("stop").disabled = !model.current;
    $("discard").disabled = model.profiles.length === 0;
    if (oldPanel !== model.panel && model.running && model.panel.includes("×"))
        size(model.panel.includes("480×480") ? 480 : 640);
    void library();
}
async function added(key) {
    filter = 0;
    highlight("filter", 0);
    await refresh();
    await select(find(key));
}
function highlight(group, i) {
    [...$(group).children].forEach((e, j) =>
        e.classList.toggle("selected", i === j),
    );
}
function size(n) {
    lcd.width = n;
    $("size").value = n;
    lcd.classList.toggle("square", n === 480);
    paint();
    describeAsset();
}
$("size").onchange = (e) => size(+e.target.value);
$("import").onclick = async () => {
    const ids = await invoke("pick");
    if (ids.length) await added(ids[0]);
};
$("settings").onclick = async () => {
    await refresh();
    $("prefs").showModal();
};
$("close").onclick = () => $("prefs").close();
$("restart").onclick = async () => {
    await invoke("start");
    setTimeout(refresh, 800);
};
$("boot").onchange = (e) => invoke("boot", { enabled: e.target.checked });
$("star").onclick = async () => {
    await invoke("favorite", { key: asset.id });
    asset.favorite = !asset.favorite;
    favoriteButton();
    await refresh();
};
$("profiles").onchange = async (e) => {
    const key = e.target.value,
        cfg = profile(key);
    await invoke("activate", { key });
    if (cfg) await select(find(cfg.asset), cfg);
    await refresh();
};
$("stop").onclick = async () => {
    await invoke("activate", { key: "" });
    await refresh();
};
function confirmDelete(question, action) {
    $("question").textContent = question;
    const d = $("confirm");
    d.returnValue = "";
    d.onclose = () => {
        if (d.returnValue === "ok") action();
    };
    d.showModal();
}
$("delete").onclick = () =>
    confirmDelete(
        "删除素材副本？原文件和已保存的播放缓存将保留。",
        async () => {
            await invoke("remove", { key: asset.id, profile: false });
            await refresh();
            await select(presets[0]);
        },
    );
$("discard").onclick = () => {
    const key = $("profiles").value;
    if (!key) {
        note("请先选择要删除的方案");
        return;
    }
    confirmDelete("停止并删除当前播放方案？", async () => {
        await invoke("activate", { key: "" });
        await invoke("remove", { key, profile: true });
        await refresh();
    });
};
$("play").onclick = () => {
    if (motion) {
        motion.paused = !motion.paused;
        showFrame(motion.pos);
    } else if (video()) {
        if (source.paused) source.play();
        else source.pause();
    }
};
for (const id of ["start", "end"]) $(id).onchange = describeAsset;
$("seek").onclick = () => seek(source, +$("start").value);
[...$("filter").children].forEach(
    (b, i) =>
        (b.onclick = () => {
            filter = i;
            highlight("filter", i);
            library();
        }),
);
[...$("fit").children].forEach(
    (b, i) =>
        (b.onclick = () => {
            p.fit = ["fill", "fit", "stretch"][i];
            controls();
        }),
);
for (const [k, name, min, max] of sliders) {
    const label = document.createElement("label");
    label.className = "slider";
    label.innerHTML =
        name +
        '<output id="' +
        k +
        'V"></output><input class="range" type="range" id="' +
        k +
        '" min="' +
        min +
        '" max="' +
        max +
        '">';
    $(k === "quality" ? "qualityRow" : "sliders").append(label);
    $(k).oninput = (e) => {
        p[k] = +e.target.value;
        controls();
    };
}
$("reset").onclick = lcd.ondblclick = () => {
    p = { ...defaults };
    controls();
    $("fps").onchange();
};
$("rotation").onclick = () => {
    p.rotation = (p.rotation + 90) % 360;
    controls();
};
for (const k of ["flipX", "flipY"])
    $(k).onclick = () => {
        p[k] = !p[k];
        controls();
    };
lcd.onpointerdown = (e) => {
    lcd.setPointerCapture(e.pointerId);
    drag = [e.clientX, e.clientY, p.x, p.y];
};
lcd.onlostpointercapture = () => {
    drag = null;
};
const clamp = (v) => Math.max(-100, Math.min(100, Math.round(v)));
lcd.onpointermove = (e) => {
    if (drag) {
        p.x = clamp(drag[2] + (100 * (e.clientX - drag[0])) / lcd.clientWidth);
        p.y = clamp(drag[3] + (100 * (e.clientY - drag[1])) / lcd.clientHeight);
        controls();
    }
};
lcd.onwheel = (e) => {
    e.preventDefault();
    p.zoom = Math.max(25, Math.min(400, p.zoom - Math.sign(e.deltaY) * 5));
    controls();
};
$("apply").onclick = async () => {
    if (job || !source) return;
    const settings = {
        ...p,
        asset: asset.id,
        name: $("name").value.trim() || asset.name,
        fps: +$("fps").value,
        start: +$("start").value,
        end: +$("end").value,
    };
    if (video() && settings.start < 0) throw Error("起点不能小于 0");
    job = true;
    ++serial;
    if (motion) {
        clearTimeout(motion.timer);
        ++motion.request;
    }
    document.querySelector("main").inert = true;
    document.querySelector("header").inert = true;
    try {
        await invoke("begin", {
            settings: JSON.stringify(settings),
            video: video(),
        });
        await encode(source, motion, settings, (i, n) =>
            note("生成播放缓存　" + (i + 1) + " / " + n),
        );
        await invoke("finish", { save: true });
        await refresh();
        note("方案已保存 · " + settings.name);
    } catch (e) {
        await invoke("finish", { save: false });
        note(e);
    } finally {
        job = false;
        document.querySelector("main").inert = false;
        document.querySelector("header").inert = false;
        if (video()) playbackUI();
        if (motion) showFrame(motion.pos);
        paint();
    }
};
async function init() {
    await listen("added", (e) =>
        e.payload.Ok ? added(e.payload.Ok) : note(e.payload.Err),
    );
    await listen("changed", refresh);
    await refresh();
    const config = profile(model.current);
    const item = find(config?.asset);
    if (serial === 0) await select(item || presets[0], item ? config : {});
}
init();
