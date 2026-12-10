const tauriCore = window.__TAURI__?.core;
const tauriEvent = window.__TAURI__?.event;

const TAB_META = {
  dashboard: ["Dashboard", "Live battery, connection state, and device summary"],
  dpi: ["DPI & LED", "Configure up to 8 DPI stages and indicator LED colors"],
  performance: ["Performance", "Polling rate, lift-off distance, debounce, and sensor features"],
  power: ["Power", "Configure 2.4GHz wireless auto-sleep timeout"],
  settings: ["Settings", "Startup behavior, custom background, and transparency"],
};

const POLLING_LABELS = {
  Hz125: "125 Hz",
  Hz250: "250 Hz",
  Hz500: "500 Hz",
  Hz1000: "1000 Hz",
};

const APPEARANCE_KEY = "vxe-appearance-v1";
const BG_DB_NAME = "vxe-control-assets";
const BG_STORE_NAME = "kv";
const BG_IMAGE_KEY = "custom-background";

const DEFAULT_APPEARANCE = {
  mode: "default",
  color: "#141821",
  fit: "cover",
  bgOpacity: 100,
  panelOpacity: 92,
  imageName: "",
};

const state = {
  snapshot: null,
  draftConfig: null,
  isDirty: false,
  isSaving: false,
  appearance: loadAppearancePrefs(),
  bgImageDataUrl: null,
};

const el = (id) => document.getElementById(id);

function loadAppearancePrefs() {
  try {
    const raw = localStorage.getItem(APPEARANCE_KEY);
    if (!raw) return { ...DEFAULT_APPEARANCE };
    return { ...DEFAULT_APPEARANCE, ...JSON.parse(raw) };
  } catch {
    return { ...DEFAULT_APPEARANCE };
  }
}

function saveAppearancePrefs() {
  try {
    localStorage.setItem(APPEARANCE_KEY, JSON.stringify(state.appearance));
  } catch {
    // Ignore storage errors if quota is restricted.
  }
}

function openAssetsDb() {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(BG_DB_NAME, 1);
    req.onupgradeneeded = () => {
      if (!req.result.objectStoreNames.contains(BG_STORE_NAME)) {
        req.result.createObjectStore(BG_STORE_NAME);
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

async function loadStoredBackgroundImage() {
  try {
    const db = await openAssetsDb();
    return await new Promise((resolve) => {
      const tx = db.transaction(BG_STORE_NAME, "readonly");
      const req = tx.objectStore(BG_STORE_NAME).get(BG_IMAGE_KEY);
      req.onsuccess = () => resolve(req.result || null);
      req.onerror = () => resolve(null);
    });
  } catch {
    return null;
  }
}

async function saveStoredBackgroundImage(dataUrl) {
  try {
    const db = await openAssetsDb();
    await new Promise((resolve, reject) => {
      const tx = db.transaction(BG_STORE_NAME, "readwrite");
      const req = dataUrl
        ? tx.objectStore(BG_STORE_NAME).put(dataUrl, BG_IMAGE_KEY)
        : tx.objectStore(BG_STORE_NAME).delete(BG_IMAGE_KEY);
      req.onsuccess = () => resolve();
      req.onerror = () => reject(req.error);
    });
  } catch (err) {
    showToast(`Failed to store image: ${err}`, "err");
  }
}

function applyAppearance() {
  const a = state.appearance;
  const bgLayer = el("bg-layer");
  document.documentElement.style.setProperty("--panel-opacity", `${a.panelOpacity}%`);
  bgLayer.style.opacity = String(a.bgOpacity / 100);

  if (a.mode === "color") {
    bgLayer.style.backgroundImage = "none";
    bgLayer.style.backgroundColor = a.color;
  } else if (a.mode === "image" && state.bgImageDataUrl) {
    bgLayer.style.backgroundColor = "transparent";
    bgLayer.style.backgroundImage = `url("${state.bgImageDataUrl}")`;
    bgLayer.style.backgroundSize = a.fit === "contain" ? "contain" : "cover";
  } else {
    bgLayer.style.backgroundImage = "none";
    bgLayer.style.backgroundColor = "Canvas";
  }

  document.querySelectorAll("#bg-mode-group .seg-btn").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.bgMode === a.mode);
  });
  el("bg-color-controls").classList.toggle("hidden", a.mode !== "color");
  el("bg-image-controls").classList.toggle("hidden", a.mode !== "image");

  el("bg-color-picker").value = a.color;
  el("bg-image-fit").value = a.fit;
  el("bg-image-name").textContent = a.imageName
    ? `Current image: ${a.imageName}`
    : state.bgImageDataUrl
      ? "Custom image loaded"
      : "No image selected";

  el("bg-opacity-slider").value = String(a.bgOpacity);
  el("bg-opacity-value").textContent = `${a.bgOpacity}%`;
  el("panel-opacity-slider").value = String(a.panelOpacity);
  el("panel-opacity-value").textContent = `${a.panelOpacity}%`;
}

function rgbToHex([r, g, b]) {
  return (
    "#" +
    [r, g, b]
      .map((n) => Math.max(0, Math.min(255, n)).toString(16).padStart(2, "0"))
      .join("")
  );
}

function hexToRgb(hex) {
  const clean = hex.replace("#", "");
  return [
    parseInt(clean.slice(0, 2), 16) || 0,
    parseInt(clean.slice(2, 4), 16) || 0,
    parseInt(clean.slice(4, 6), 16) || 0,
  ];
}

function formatDuration(seconds) {
  if (seconds < 60) return `${seconds} s`;
  const mins = Math.floor(seconds / 60);
  const rem = seconds % 60;
  return rem === 0 ? `${mins} min (${seconds} s)` : `${mins}m ${rem}s (${seconds} s)`;
}

function showToast(msg, kind = "ok") {
  const toastEl = el("toast");
  toastEl.textContent = msg;
  toastEl.className = `toast ${kind}`;
  clearTimeout(showToast._timer);
  showToast._timer = setTimeout(() => {
    toastEl.classList.add("hidden");
  }, 3500);
}

function setDirty(dirty) {
  state.isDirty = dirty;
  el("dirty-badge").classList.toggle("hidden", !dirty);
}

function cloneConfig(cfg) {
  return cfg ? JSON.parse(JSON.stringify(cfg)) : null;
}

function switchTab(tabId) {
  document.querySelectorAll(".nav-item").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.tab === tabId);
  });
  document.querySelectorAll(".panel").forEach((panel) => {
    panel.classList.toggle("active", panel.id === `tab-${tabId}`);
  });
  const [title, sub] = TAB_META[tabId] || TAB_META.dashboard;
  el("page-title").textContent = title;
  el("page-subtitle").textContent = sub;
}

function renderDashboard() {
  const snap = state.snapshot;
  if (!snap) return;

  const dot = el("status-dot");
  const mode = snap.connection_mode;
  const batt = snap.battery;

  if (mode === "disconnected") {
    dot.className = "dot err";
    el("connection-status").textContent = "Disconnected";
    el("mode-badge").textContent = "Disconnected";
  } else if (batt?.sleeping) {
    dot.className = "dot warn";
    el("connection-status").textContent = `${batt.level_percent}% · Sleeping`;
    el("mode-badge").textContent = "2.4GHz (Sleeping)";
  } else {
    dot.className = "dot ok";
    const modeLabel = mode === "wired" ? "Wired" : "2.4GHz";
    const pctText = batt ? `${batt.level_percent}% · ` : "";
    el("connection-status").textContent = `${pctText}${modeLabel}`;
    el("mode-badge").textContent = mode === "wired" ? "Wired USB-C" : "Wireless 2.4GHz";
  }

  el("sleep-banner").classList.toggle("hidden", !batt?.sleeping);

  el("dev-product").textContent = snap.product_name || "—";
  el("dev-ids").textContent =
    snap.vendor_id != null && snap.product_id != null
      ? `${snap.vendor_id.toString(16).toUpperCase().padStart(4, "0")}:${snap.product_id
          .toString(16)
          .toUpperCase()
          .padStart(4, "0")}`
      : "—";
  el("dev-fw").textContent = snap.firmware_version || "—";
  el("dev-status-msg").textContent = snap.status_message || "—";

  if (batt) {
    el("battery-percent").textContent = `${batt.level_percent}%`;
    el("battery-voltage").textContent = batt.voltage_mv ? `${batt.voltage_mv} mV` : "—";
    const fill = el("battery-fill");
    fill.style.width = `${Math.max(0, Math.min(100, batt.level_percent))}%`;
    fill.className = "battery-fill";
    if (batt.level_percent <= 20) fill.classList.add("low");
    else if (batt.level_percent <= 45) fill.classList.add("mid");

    el("battery-state-badge").textContent = batt.charging
      ? "Charging"
      : batt.wired
        ? "Wired / Full"
        : batt.sleeping
          ? "Cached (Sleep)"
          : "Discharging";
  } else {
    el("battery-percent").textContent = "--%";
    el("battery-voltage").textContent = "— mV";
    el("battery-fill").style.width = "0%";
    el("battery-state-badge").textContent = "—";
  }

  const cfg = snap.config;
  if (cfg) {
    const activeStage = cfg.dpi_stages?.[cfg.active_dpi_stage];
    el("sum-dpi").textContent = activeStage ? `${activeStage.dpi} DPI` : "—";
    el("sum-polling").textContent = POLLING_LABELS[cfg.polling_rate] || cfg.polling_rate;
    el("sum-debounce").textContent = `${cfg.debounce_ms} ms`;
    el("sum-lod").textContent = `${cfg.lod_mm} mm`;
    el("sum-sleep").textContent = formatDuration(cfg.sleep_timeout_seconds);
  } else {
    el("sum-dpi").textContent = "—";
    el("sum-polling").textContent = "—";
    el("sum-debounce").textContent = "—";
    el("sum-lod").textContent = "—";
    el("sum-sleep").textContent = "—";
  }
}

function renderDpiEditor() {
  const cfg = state.draftConfig;
  const listEl = el("dpi-stage-list");
  if (!cfg) {
    listEl.innerHTML = `<p class="muted">Connect and wake the mouse to load DPI settings.</p>`;
    return;
  }

  el("dpi-stage-count").value = String(cfg.max_dpi_stages);
  listEl.innerHTML = "";

  cfg.dpi_stages.forEach((stage, idx) => {
    const enabled = idx < cfg.max_dpi_stages;
    const isActive = idx === cfg.active_dpi_stage;

    const row = document.createElement("div");
    row.className = `dpi-row${enabled ? "" : " disabled"}${isActive ? " active-stage" : ""}`;

    const radioWrap = document.createElement("label");
    radioWrap.className = "dpi-stage-select";
    const radio = document.createElement("input");
    radio.type = "radio";
    radio.name = "active_dpi_stage";
    radio.checked = isActive;
    radio.disabled = !enabled;
    radio.addEventListener("change", () => {
      cfg.active_dpi_stage = idx;
      setDirty(true);
      renderDpiEditor();
    });
    const labelSpan = document.createElement("span");
    labelSpan.textContent = `Stage ${idx + 1}`;
    radioWrap.append(radio, labelSpan);

    const sliderWrap = document.createElement("div");
    sliderWrap.className = "dpi-slider-wrap";

    const slider = document.createElement("input");
    slider.type = "range";
    slider.min = "50";
    slider.max = "18000";
    slider.step = "50";
    slider.value = String(stage.dpi);
    slider.disabled = !enabled;

    const presets = document.createElement("div");
    presets.className = "preset-row";
    presets.style.margin = "0";
    [400, 800, 1600, 3200].forEach((presetVal) => {
      const chip = document.createElement("button");
      chip.type = "button";
      chip.className = `chip${stage.dpi === presetVal ? " active" : ""}`;
      chip.textContent = String(presetVal);
      chip.disabled = !enabled;
      chip.addEventListener("click", () => {
        stage.dpi = presetVal;
        setDirty(true);
        renderDpiEditor();
      });
      presets.appendChild(chip);
    });

    sliderWrap.append(slider, presets);

    const numInput = document.createElement("input");
    numInput.type = "number";
    numInput.min = "50";
    numInput.max = "18000";
    numInput.step = "50";
    numInput.value = String(stage.dpi);
    numInput.disabled = !enabled;
    numInput.style.width = "88px";

    slider.addEventListener("input", () => {
      stage.dpi = Number(slider.value);
      numInput.value = slider.value;
      setDirty(true);
    });

    numInput.addEventListener("change", () => {
      const snapped = Math.max(50, Math.min(18000, Math.round(Number(numInput.value || 800) / 50) * 50));
      stage.dpi = snapped;
      setDirty(true);
      renderDpiEditor();
    });

    const colorInput = document.createElement("input");
    colorInput.type = "color";
    colorInput.value = rgbToHex(stage.color_rgb);
    colorInput.disabled = !enabled;
    colorInput.title = "Stage indicator LED color";
    colorInput.addEventListener("input", () => {
      stage.color_rgb = hexToRgb(colorInput.value);
      setDirty(true);
    });

    row.append(radioWrap, sliderWrap, numInput, colorInput);
    listEl.appendChild(row);
  });
}

function renderPerformanceEditor() {
  const cfg = state.draftConfig;
  if (!cfg) return;

  document.querySelectorAll("#polling-group .seg-btn").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.polling === cfg.polling_rate);
  });

  document.querySelectorAll("#lod-group .seg-btn").forEach((btn) => {
    btn.classList.toggle("active", Number(btn.dataset.lod) === cfg.lod_mm);
  });

  el("debounce-slider").value = String(cfg.debounce_ms);
  el("debounce-value").textContent = `${cfg.debounce_ms} ms`;

  el("opt-motion-sync").checked = !!cfg.motion_sync;
  el("opt-angle-snap").checked = !!cfg.angle_snapping;
  el("opt-ripple").checked = !!cfg.ripple_control;
  el("opt-high-perf").checked = !!cfg.sensor_high_performance;
}

function renderPowerEditor() {
  const cfg = state.draftConfig;
  if (!cfg) return;

  el("sleep-slider").value = String(cfg.sleep_timeout_seconds);
  el("sleep-value").textContent = formatDuration(cfg.sleep_timeout_seconds);

  document.querySelectorAll("#sleep-presets .chip").forEach((btn) => {
    btn.classList.toggle("active", Number(btn.dataset.sleep) === cfg.sleep_timeout_seconds);
  });
}

function updateActionButtons() {
  const sleeping = !!state.snapshot?.battery?.sleeping;
  const disconnected = !state.snapshot || state.snapshot.connection_mode === "disconnected";
  const disabled = state.isSaving || disconnected || sleeping || !state.draftConfig;

  ["btn-apply-dpi", "btn-apply-perf", "btn-apply-power"].forEach((id) => {
    el(id).disabled = disabled;
  });
}

function applySnapshot(snapshot, forceDraftSync = false) {
  state.snapshot = snapshot;
  if (snapshot.config && (forceDraftSync || !state.isDirty || !state.draftConfig)) {
    state.draftConfig = cloneConfig(snapshot.config);
    setDirty(false);
    renderDpiEditor();
    renderPerformanceEditor();
    renderPowerEditor();
  }
  renderDashboard();
  updateActionButtons();
}

async function refreshSnapshot(forceRefresh = false) {
  if (!tauriCore) {
    el("connection-status").textContent = "Preview mode (no Tauri)";
    el("endpoint-list").textContent = "Run via Tauri to connect to hardware.";
    return;
  }

  try {
    const [snap, endpoints] = await Promise.all([
      tauriCore.invoke("get_snapshot", { forceRefresh }),
      tauriCore.invoke("probe_endpoints"),
    ]);
    applySnapshot(snap, forceRefresh);
    el("endpoint-list").textContent = JSON.stringify(endpoints, null, 2);
  } catch (err) {
    showToast(String(err), "err");
  }
}

async function loadAutostartState() {
  if (!tauriCore) return;
  try {
    const enabled = await tauriCore.invoke("get_autostart");
    el("opt-autostart").checked = !!enabled;
  } catch (err) {
    showToast(String(err), "err");
  }
}

async function saveDraftConfig() {
  if (!tauriCore || !state.draftConfig || state.isSaving) return;
  state.isSaving = true;
  updateActionButtons();

  try {
    const snap = await tauriCore.invoke("apply_config", { config: state.draftConfig });
    applySnapshot(snap, true);
    showToast("Saved & verified via read-back", "ok");
  } catch (err) {
    showToast(`Save failed: ${err}`, "err");
  } finally {
    state.isSaving = false;
    updateActionButtons();
  }
}

function discardDraft() {
  if (state.snapshot?.config) {
    state.draftConfig = cloneConfig(state.snapshot.config);
    setDirty(false);
    renderDpiEditor();
    renderPerformanceEditor();
    renderPowerEditor();
    showToast("Reverted unsaved changes", "ok");
  }
}

function wireEvents() {
  document.querySelectorAll(".nav-item").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });

  el("btn-refresh").addEventListener("click", () => refreshSnapshot(true));
  el("btn-apply-dpi").addEventListener("click", saveDraftConfig);
  el("btn-apply-perf").addEventListener("click", saveDraftConfig);
  el("btn-apply-power").addEventListener("click", saveDraftConfig);
  el("btn-discard-dpi").addEventListener("click", discardDraft);
  el("btn-discard-perf").addEventListener("click", discardDraft);
  el("btn-discard-power").addEventListener("click", discardDraft);

  el("dpi-stage-count").addEventListener("change", (e) => {
    if (!state.draftConfig) return;
    const count = Number(e.target.value);
    state.draftConfig.max_dpi_stages = count;
    if (state.draftConfig.active_dpi_stage >= count) {
      state.draftConfig.active_dpi_stage = count - 1;
    }
    state.draftConfig.dpi_stages.forEach((s, i) => {
      s.enabled = i < count;
    });
    setDirty(true);
    renderDpiEditor();
  });

  document.querySelectorAll("#polling-group .seg-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (!state.draftConfig) return;
      state.draftConfig.polling_rate = btn.dataset.polling;
      setDirty(true);
      renderPerformanceEditor();
    });
  });

  document.querySelectorAll("#lod-group .seg-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (!state.draftConfig) return;
      state.draftConfig.lod_mm = Number(btn.dataset.lod);
      setDirty(true);
      renderPerformanceEditor();
    });
  });

  el("debounce-slider").addEventListener("input", (e) => {
    if (!state.draftConfig) return;
    state.draftConfig.debounce_ms = Number(e.target.value);
    el("debounce-value").textContent = `${state.draftConfig.debounce_ms} ms`;
    setDirty(true);
  });

  [
    ["opt-motion-sync", "motion_sync"],
    ["opt-angle-snap", "angle_snapping"],
    ["opt-ripple", "ripple_control"],
    ["opt-high-perf", "sensor_high_performance"],
  ].forEach(([id, key]) => {
    el(id).addEventListener("change", (e) => {
      if (!state.draftConfig) return;
      state.draftConfig[key] = e.target.checked;
      setDirty(true);
    });
  });

  el("sleep-slider").addEventListener("input", (e) => {
    if (!state.draftConfig) return;
    state.draftConfig.sleep_timeout_seconds = Number(e.target.value);
    setDirty(true);
    renderPowerEditor();
  });

  document.querySelectorAll("#sleep-presets .chip").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (!state.draftConfig) return;
      state.draftConfig.sleep_timeout_seconds = Number(btn.dataset.sleep);
      setDirty(true);
      renderPowerEditor();
    });
  });

  el("opt-autostart").addEventListener("change", async (e) => {
    if (!tauriCore) return;
    const targetState = e.target.checked;
    try {
      const actual = await tauriCore.invoke("set_autostart", { enabled: targetState });
      e.target.checked = !!actual;
      showToast(actual ? "Enabled Start with Windows" : "Disabled Start with Windows", "ok");
    } catch (err) {
      e.target.checked = !targetState;
      showToast(`Autostart failed: ${err}`, "err");
    }
  });

  document.querySelectorAll("#bg-mode-group .seg-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.appearance.mode = btn.dataset.bgMode;
      saveAppearancePrefs();
      applyAppearance();
    });
  });

  el("bg-color-picker").addEventListener("input", (e) => {
    state.appearance.mode = "color";
    state.appearance.color = e.target.value;
    saveAppearancePrefs();
    applyAppearance();
  });

  el("bg-image-fit").addEventListener("change", (e) => {
    state.appearance.fit = e.target.value;
    saveAppearancePrefs();
    applyAppearance();
  });

  el("bg-image-file").addEventListener("change", (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = async () => {
      const dataUrl = String(reader.result || "");
      state.bgImageDataUrl = dataUrl;
      state.appearance.mode = "image";
      state.appearance.imageName = file.name;
      await saveStoredBackgroundImage(dataUrl);
      saveAppearancePrefs();
      applyAppearance();
      showToast(`Background updated (${file.name})`, "ok");
    };
    reader.readAsDataURL(file);
  });

  el("btn-clear-bg-image").addEventListener("click", async () => {
    state.bgImageDataUrl = null;
    state.appearance.imageName = "";
    if (state.appearance.mode === "image") {
      state.appearance.mode = "default";
    }
    el("bg-image-file").value = "";
    await saveStoredBackgroundImage(null);
    saveAppearancePrefs();
    applyAppearance();
    showToast("Cleared custom image", "ok");
  });

  el("bg-opacity-slider").addEventListener("input", (e) => {
    state.appearance.bgOpacity = Number(e.target.value);
    saveAppearancePrefs();
    applyAppearance();
  });

  el("panel-opacity-slider").addEventListener("input", (e) => {
    state.appearance.panelOpacity = Number(e.target.value);
    saveAppearancePrefs();
    applyAppearance();
  });

  el("btn-reset-appearance").addEventListener("click", async () => {
    state.appearance = { ...DEFAULT_APPEARANCE };
    state.bgImageDataUrl = null;
    el("bg-image-file").value = "";
    await saveStoredBackgroundImage(null);
    saveAppearancePrefs();
    applyAppearance();
    showToast("Reset appearance to default", "ok");
  });

  if (tauriEvent) {
    tauriEvent.listen("device-snapshot", (event) => {
      applySnapshot(event.payload, false);
    });
  }
}

async function init() {
  state.bgImageDataUrl = await loadStoredBackgroundImage();
  applyAppearance();
  wireEvents();
  await Promise.all([refreshSnapshot(true), loadAutostartState()]);
}

init();
