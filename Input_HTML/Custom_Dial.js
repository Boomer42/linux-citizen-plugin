/**
 * Custom_Dial.js — Logic Engine for "Custom Dial Control" (UUID: ScrollWheelDial)
 *
 * FOR HUMANS (NO CODING REQUIRED):
 * Lets a single physical Stream Deck / OpenDeck encoder dial act either as:
 *   1. A classic Mouse Scroll Wheel (1x–10x sensitivity), OR
 *   2. Custom Left Turn + Right Turn keybinds (any Star Citizen action or Custom key combo)
 * PLUS independent Dial Press and Dial Toggle actions (each supporting Tap, Hold, or Timed Hold)
 * that work in BOTH Scroll Wheel mode and Custom Keys mode!
 *
 * FOR FUTURE AIs:
 * - Always merge from `SettingsManager.lastSettings` when calling `setSettings` so custom icons
 *   (`img_default`, `img_pressed`, `img_toggle`) and `instance_id` are never wiped.
 * - Uses `splitKeySequence()` (`n+`-safe) so Numpad Plus combos stay intact.
 * - Backward-compatible with legacy ScrollWheelDial profiles (missing `dial_mode` defaults to `"scroll"`).
 */

let websocket = null;
let pluginUUID = null;
let resolvedBinds = {};

const defaultSlot = () => ({
    bind_type: "none",
    action_id: "",
    key: "",
    hold_mode: "tap",
    hold_duration_ms: 1500
});

let dialState = {
    dial_mode: "scroll",
    sensitivity: 1,
    left_bind: defaultSlot(),
    right_bind: defaultSlot(),
    press_bind: defaultSlot(),
    toggle_bind: defaultSlot(),
    page_turn_mode: "current_category",
    page_press_mode: "home",
    page_wrap_around: false,
    page_reverse_dir: false,
    page_dial_sensitivity: 1
};
let activePageDisplay = "Home";

// Modal editing state
let activeModalSlot = null; // "left" | "right" | "press" | "toggle"
let modalSequence = [];
let modalShift = false;
let modalCaps = false;
let modalSelectedAction = "";

const SLOT_LABELS = {
    left: "Left Turn",
    right: "Right Turn",
    press: "Dial Press",
    toggle: "Dial Toggle"
};

function splitKeySequence(seqStr) {
    if (!seqStr) return [];
    return seqStr
        .replace(/\bn\+(?=\+|$)/gi, 'n__PLUS__')
        .split('+')
        .map(k => k.trim().replace(/n__PLUS__/gi, 'n+'))
        .filter(k => k.length > 0);
}

function formatSeqLabel(seqStr) {
    if (!seqStr) return "";
    let rShift = false;
    let rCaps = false;
    return splitKeySequence(seqStr).map(key => {
        if (key === "LShift" || key === "RShift") rShift = !rShift;
        if (key === "Caps") rCaps = !rCaps;
        let label = key;
        if (key.length === 1 && key >= 'a' && key <= 'z') {
            label = (rShift !== rCaps) ? key.toUpperCase() : key;
        } else if (key.startsWith('n') && key.length > 1) {
            label = key === "nent" ? "Ent" : key.substring(1);
        } else if (key === "MouseX_Right") label = "X+";
        else if (key === "MouseX_Left") label = "X-";
        else if (key === "MouseY_Up") label = "Y+";
        else if (key === "MouseY_Down") label = "Y-";
        return label;
    }).join('+');
}

function getCitizenName(actionId) {
    if (!window.SC_ACTIONS) return actionId;
    const found = window.SC_ACTIONS.find(a => a.id === actionId);
    return found ? found.name : actionId;
}

function slotObj(slotKey) {
    return dialState[`${slotKey}_bind`];
}

function normalizeSlot(raw) {
    return {
        bind_type: (raw && raw.bind_type) ? raw.bind_type : "none",
        action_id: (raw && raw.action_id) ? raw.action_id : "",
        key: (raw && raw.key) ? raw.key : "",
        hold_mode: (raw && raw.hold_mode) ? raw.hold_mode : "tap",
        hold_duration_ms: (raw && raw.hold_duration_ms) ? Number(raw.hold_duration_ms) : 1500
    };
}

async function connectElgatoStreamDeckSocket(inPort, inPropertyInspectorUUID, inRegisterEvent, inInfo, inActionInfo) {
    pluginUUID = inPropertyInspectorUUID;
    await SettingsManager.init('settings-container', 'gear-toggle', inPropertyInspectorUUID);

    buildModalKeyboard();
    populateModalCategories();

    websocket = new WebSocket("ws://localhost:" + inPort);
    window.websocket = websocket;

    websocket.onopen = () => {
        websocket.send(JSON.stringify({ event: inRegisterEvent, uuid: inPropertyInspectorUUID }));
        websocket.send(JSON.stringify({ event: "getSettings", context: inPropertyInspectorUUID }));
        websocket.send(JSON.stringify({ event: "getGlobalSettings", context: inPropertyInspectorUUID }));
        SettingsManager.sendMessageToPlugin("requestAllResolvedBinds");
        SettingsManager.sendMessageToPlugin("requestVirtualPageState");
    };

    websocket.onmessage = (event) => {
        const data = JSON.parse(event.data);

        if (data.event === "didReceiveSettings") {
            const s = data.payload.settings || data.payload || {};
            if (s.identifier) {
                document.getElementById('action-id-display').innerText = s.identifier;
            }
            dialState.dial_mode = s.dial_mode || "scroll";
            dialState.sensitivity = s.sensitivity ? Number(s.sensitivity) : 1;
            dialState.left_bind = normalizeSlot(s.left_bind);
            dialState.right_bind = normalizeSlot(s.right_bind);
            dialState.press_bind = normalizeSlot(s.press_bind);
            dialState.toggle_bind = normalizeSlot(s.toggle_bind);
            dialState.page_turn_mode = s.page_turn_mode || "current_category";
            dialState.page_press_mode = s.page_press_mode || "home";
            dialState.page_wrap_around = !!s.page_wrap_around;
            dialState.page_reverse_dir = !!s.page_reverse_dir;
            dialState.page_dial_sensitivity = Math.min(6, Math.max(1, parseInt(s.page_dial_sensitivity, 10) || 1));

            SettingsManager.updateUI(s);
            renderAllSlots();
        }

        if (data.event === "sendToPropertyInspector") {
            const ev = data.payload?.event;
            const pl = data.payload?.payload;
            if (ev === "updateActionID" && pl?.identifier) {
                const el = document.getElementById('action-id-display');
                if (el) el.innerText = pl.identifier;
                if (SettingsManager.lastSettings) SettingsManager.lastSettings.identifier = pl.identifier;
            }
            if (ev === "updateAllResolvedBinds") {
                resolvedBinds = pl?.binds || {};
                renderAllSlots();
            }
            if (ev === "updateActiveVirtualPage" && pl) {
                activePageDisplay = pl.active_page_display || pl.active_page || "Home";
                const lbl = document.getElementById('pd-live-page');
                if (lbl) lbl.textContent = activePageDisplay;
            }
            SettingsManager.handlePluginMessage(data);
        }
    };
}

function resolveSafeSlotId() {
    const live = SettingsManager.lastSettings?.identifier;
    if (live && live !== "--") return live;
    const domTxt = (document.getElementById('action-id-display')?.innerText || "").trim();
    return (domTxt && domTxt !== "--") ? domTxt : "";
}

function saveDialSettings(logSummary) {
    if (!websocket) return;
    const slotId = resolveSafeSlotId();
    const newSettings = {
        ...(SettingsManager.lastSettings || {}),
        identifier: slotId,
        instance_id: SettingsManager.lastSettings?.instance_id || "",
        dial_mode: dialState.dial_mode,
        sensitivity: dialState.sensitivity,
        left_bind: dialState.left_bind,
        right_bind: dialState.right_bind,
        press_bind: dialState.press_bind,
        toggle_bind: dialState.toggle_bind,
        page_turn_mode: dialState.page_turn_mode,
        page_press_mode: dialState.page_press_mode,
        page_wrap_around: dialState.page_wrap_around,
        page_reverse_dir: dialState.page_reverse_dir,
        page_dial_sensitivity: dialState.page_dial_sensitivity
    };

    if (logSummary) {
        SettingsManager.logToPlugin(`${slotId || "CDC"} ${logSummary}`, "SETTINGS");
    }
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: newSettings
    }));
    SettingsManager.updateUI(newSettings);
}

function onDialModeChanged(mode) {
    dialState.dial_mode = mode;
    renderAllSlots();
    saveDialSettings(`Dial Turn Mode -> '${mode}'`);
}

function onPageTurnModeChanged(turnMode) {
    dialState.page_turn_mode = turnMode || "current_category";
    renderAllSlots();
    saveDialSettings(`Page Dial Twist -> '${dialState.page_turn_mode}'`);
}

function onPagePressModeChanged(pressMode) {
    dialState.page_press_mode = pressMode || "home";
    renderAllSlots();
    saveDialSettings(`Page Dial Press -> '${dialState.page_press_mode}'`);
}

function onPageDialOptChanged() {
    dialState.page_wrap_around = !!document.getElementById('pd-wrap-chk')?.checked;
    dialState.page_reverse_dir = !!document.getElementById('pd-rev-chk')?.checked;
    saveDialSettings(`Page Dial opts -> wrap=${dialState.page_wrap_around}, rev=${dialState.page_reverse_dir}`);
}

function testPageDial(action) {
    SettingsManager.logToPlugin(`Page Dial PI test step -> '${action}'`, "DIAL");
    SettingsManager.sendMessageToPlugin("pageDialTestStep", { action });
}

// FOR HUMANS: The slider moves left (Low sensitivity = 6 clicks/page) to right (High sensitivity = 1 click/page)
// so sliding right always feels "faster / more sensitive", matching the Scroll Speed slider.
function sliderValToPageClicks(sliderVal) {
    const v = Math.min(6, Math.max(1, parseInt(sliderVal, 10) || 6));
    return 7 - v;
}

function pageClicksToSliderVal(clicks) {
    const c = Math.min(6, Math.max(1, parseInt(clicks, 10) || 1));
    return 7 - c;
}

function updatePageDialSensBadgeFromClicks(clicks) {
    const c = Math.min(6, Math.max(1, parseInt(clicks, 10) || 1));
    const el = document.getElementById('pd-sens-val');
    if (el) {
        el.innerText = c === 1 ? "1 click" : `${c} clicks`;
        el.title = c === 1
            ? "Instant — flips 1 page on every physical dial click"
            : `Requires ${c} physical dial clicks in the same direction per page flip`;
    }
}

function updatePageDialSensDisplay(sliderVal) {
    updatePageDialSensBadgeFromClicks(sliderValToPageClicks(sliderVal));
}

function savePageDialSensitivity(sliderVal) {
    dialState.page_dial_sensitivity = sliderValToPageClicks(sliderVal);
    updatePageDialSensBadgeFromClicks(dialState.page_dial_sensitivity);
    const label = dialState.page_dial_sensitivity === 1 ? "1 click/page (Instant)" : `${dialState.page_dial_sensitivity} clicks/page`;
    saveDialSettings(`Page Dial Sensitivity -> ${label}`);
}

function updateSensDisplay(val) {
    const el = document.getElementById('sens-val');
    if (el) el.innerText = val + "x";
}

function saveSensitivity(val) {
    dialState.sensitivity = parseInt(val, 10) || 1;
    updateSensDisplay(dialState.sensitivity);
    saveDialSettings(`Scroll Sensitivity -> ${dialState.sensitivity}x`);
}

function onSlotModeChanged(slotKey, mode) {
    const slot = slotObj(slotKey);
    slot.hold_mode = mode;
    renderSlotControls(slotKey);
    saveDialSettings(`${slotKey} mode -> '${mode}' (${slot.hold_duration_ms}ms)`);
}

function onSlotDurChanged(slotKey, rawSec) {
    let sec = parseFloat(rawSec);
    if (isNaN(sec)) sec = 1.5;
    sec = Math.min(30, Math.max(0.05, sec));
    const slot = slotObj(slotKey);
    slot.hold_duration_ms = Math.round(sec * 1000);
    renderSlotControls(slotKey);
    saveDialSettings(`${slotKey} timed hold -> ${slot.hold_duration_ms}ms`);
}

function clearSlot(slotKey) {
    const slot = slotObj(slotKey);
    slot.bind_type = "none";
    slot.action_id = "";
    slot.key = "";
    renderAllSlots();
    saveDialSettings(`Cleared ${slotKey} binding`);
}

function isSlotBound(slotKey) {
    const s = slotObj(slotKey);
    return !!((s.bind_type === "custom" && s.key) || (s.bind_type === "citizen" && s.action_id));
}

function renderAllSlots() {
    const modeSel = document.getElementById('dial-mode-select');
    if (modeSel) modeSel.value = dialState.dial_mode;
    document.querySelectorAll('#dial-mode-seg .studio-seg-btn').forEach(btn => {
        btn.classList.toggle('active', btn.dataset.dmode === dialState.dial_mode);
    });

    const sensSlider = document.getElementById('sens-slider');
    if (sensSlider) sensSlider.value = dialState.sensitivity;
    updateSensDisplay(dialState.sensitivity);

    const isCustomTurn = dialState.dial_mode === "custom";
    const isPageDial = dialState.dial_mode === "page_dial";
    const scrollCard = document.getElementById('scroll-card');
    const pageDialPanel = document.getElementById('page-dial-panel');
    const rowLeft = document.getElementById('row-left');
    const rowRight = document.getElementById('row-right');
    const rowPress = document.getElementById('row-press');
    const rowToggle = document.getElementById('row-toggle');

    if (scrollCard) scrollCard.classList.toggle('hidden-row', isCustomTurn || isPageDial);
    if (pageDialPanel) pageDialPanel.classList.toggle('hidden-row', !isPageDial);
    if (rowLeft) rowLeft.classList.toggle('hidden-row', !isCustomTurn);
    if (rowRight) rowRight.classList.toggle('hidden-row', !isCustomTurn);
    if (rowPress) rowPress.classList.toggle('hidden-row', isPageDial);
    if (rowToggle) rowToggle.classList.toggle('hidden-row', isPageDial);

    // Sync Page Dial Control controls
    document.querySelectorAll('#pd-turn-seg .studio-seg-btn').forEach(btn => {
        btn.classList.toggle('active', btn.dataset.pturn === dialState.page_turn_mode);
    });
    document.querySelectorAll('#pd-press-seg .studio-seg-btn').forEach(btn => {
        btn.classList.toggle('active', btn.dataset.ppress === dialState.page_press_mode);
    });
    const wrapChk = document.getElementById('pd-wrap-chk');
    if (wrapChk) wrapChk.checked = !!dialState.page_wrap_around;
    const revChk = document.getElementById('pd-rev-chk');
    if (revChk) revChk.checked = !!dialState.page_reverse_dir;
    const pdSensSlider = document.getElementById('pd-sens-slider');
    if (pdSensSlider) pdSensSlider.value = pageClicksToSliderVal(dialState.page_dial_sensitivity);
    updatePageDialSensBadgeFromClicks(dialState.page_dial_sensitivity);
    const livePg = document.getElementById('pd-live-page');
    if (livePg) livePg.textContent = activePageDisplay;

    ['left', 'right', 'press', 'toggle'].forEach(key => {
        renderSlotTarget(key);
        renderSlotControls(key);
    });

    // Mutually exclusive UI lock: setting Press greys out Toggle, setting Toggle greys out Press.
    const pressSet = isSlotBound('press');
    const toggleSet = isSlotBound('toggle');
    const disableToggle = pressSet && !toggleSet;
    const disablePress = toggleSet && !pressSet;

    if (rowToggle) {
        rowToggle.classList.toggle('slot-disabled', disableToggle);
        rowToggle.querySelectorAll('button, select, input').forEach(el => { el.disabled = disableToggle; });
    }
    if (rowPress) {
        rowPress.classList.toggle('slot-disabled', disablePress);
        rowPress.querySelectorAll('button, select, input').forEach(el => { el.disabled = disablePress; });
    }
}

function renderSlotControls(slotKey) {
    const slot = slotObj(slotKey);
    const modeSel = document.getElementById(`mode-${slotKey}`);
    const durWrap = document.getElementById(`dur-wrap-${slotKey}`);
    const durInput = document.getElementById(`dur-${slotKey}`);

    if (modeSel) modeSel.value = slot.hold_mode || "tap";
    if (durWrap) durWrap.classList.toggle('visible', slot.hold_mode === "timed");
    if (durInput) {
        const ms = slot.hold_duration_ms || 1500;
        durInput.value = (ms / 1000).toFixed(ms % 100 === 0 ? 1 : 2);
    }
}

function renderSlotTarget(slotKey) {
    const container = document.getElementById(`target-${slotKey}`);
    if (!container) return;
    const slot = slotObj(slotKey);
    container.innerHTML = "";

    const isSet = (slot.bind_type === "custom" && slot.key) || (slot.bind_type === "citizen" && slot.action_id);
    const icoKb = window.HUDIcons ? HUDIcons.svg('keyboard', 12) : '';
    const icoShip = window.HUDIcons ? HUDIcons.svg('ship', 12) : '';
    if (!isSet) {
        container.innerHTML = `
            <div class="slot-pick-btns">
                <button class="slot-pick-btn" style="display:inline-flex;align-items:center;justify-content:center;gap:4px;" title="Assign a Custom virtual keyboard / mouse key combo to ${SLOT_LABELS[slotKey]}" onclick="openKeyboardModal('${slotKey}')">${icoKb} Custom</button>
                <button class="slot-pick-btn" style="display:inline-flex;align-items:center;justify-content:center;gap:4px;" title="Assign an auto-synced Star Citizen action to ${SLOT_LABELS[slotKey]}" onclick="openCitizenModal('${slotKey}')">${icoShip} Citizen</button>
            </div>
        `;
        return;
    }

    const box = document.createElement('div');
    box.className = "slot-bound-box";
    box.title = `Click to edit ${SLOT_LABELS[slotKey]} binding`;
    box.onclick = () => {
        if (slot.bind_type === "custom") openKeyboardModal(slotKey);
        else openCitizenModal(slotKey);
    };

    if (slot.bind_type === "custom") {
        const pretty = formatSeqLabel(slot.key);
        box.innerHTML = `
            <span class="slot-bound-label" style="display:inline-flex;align-items:center;gap:5px;">${icoKb}<span>Custom</span></span>
            <span class="res-key-highlight" style="font-size:10px !important; padding:0 5px !important;">${pretty}</span>
        `;
    } else {
        const name = getCitizenName(slot.action_id);
        const key = resolvedBinds[slot.action_id] || "NONE";
        const keyClass = key !== "NONE" ? "res-key-highlight" : "res-key-none";
        box.innerHTML = `
            <span class="slot-bound-label" style="display:inline-flex;align-items:center;gap:5px;" title="${name} (${slot.action_id})">${icoShip}<span style="overflow:hidden;text-overflow:ellipsis;">${name}</span></span>
            <span class="${keyClass}" style="font-size:10px !important; padding:0 5px !important;">${key.replace(/^n(?=\d)/, '')}</span>
        `;
    }

    const clearBtn = document.createElement('button');
    clearBtn.className = "slot-clear-btn";
    clearBtn.title = `Clear ${SLOT_LABELS[slotKey]} binding`;
    clearBtn.innerHTML = "&times;";
    clearBtn.onclick = () => clearSlot(slotKey);

    container.appendChild(box);
    container.appendChild(clearBtn);
}

/* =========================================================================
   MODAL 1: VIRTUAL KEYBOARD + MOUSE DIAGRAM PICKER
   ========================================================================= */
function buildModalKeyboard() {
    const mainBlock = document.getElementById('main-block');
    const navBlock = document.getElementById('nav-block');
    const numpadBlock = document.getElementById('numpad-block');
    const wrapper = document.querySelector('#keyboard-modal .keyboard-wrapper');
    if (!mainBlock || !wrapper) return;

    const divider = document.createElement('div');
    divider.style.cssText = 'width:1px; background:var(--od-border); opacity:0.3; margin:0 4px;';
    wrapper.appendChild(divider);

    const mouseBlock = document.createElement('div');
    mouseBlock.className = 'mouse-diagram';
    mouseBlock.innerHTML = `
        <div class="key m-axis-y-plus" data-key="MouseY_Up" title="Mouse Move Up">Y+</div>
        <div class="key m-axis-x-minus" data-key="MouseX_Left" title="Mouse Move Left">X-</div>
        <div class="key m-lmb" data-key="Mouse1" title="Left Mouse Button">M1</div>
        <div class="key m-scru" data-key="Scroll Up" title="Mouse Scroll Up">SU</div>
        <div class="key m-mmb" data-key="Mouse3" title="Middle Mouse Button">M3</div>
        <div class="key m-scrd" data-key="Scroll Down" title="Mouse Scroll Down">SD</div>
        <div class="key m-rmb" data-key="Mouse2" title="Right Mouse Button">M2</div>
        <div class="m-body"></div>
        <div class="key m-axis-x-plus" data-key="MouseX_Right" title="Mouse Move Right">X+</div>
        <div class="key m-axis-y-minus" data-key="MouseY_Down" title="Mouse Move Down">Y-</div>
    `;
    wrapper.appendChild(mouseBlock);
    mouseBlock.querySelectorAll('.key').forEach(el => {
        el.onclick = () => toggleModalKey(el.dataset.key);
    });

    const layout = [
        { block: mainBlock, rows: [
            ["Esc", "gap", "F1", "F2", "F3", "F4", "gap", "F5", "F6", "F7", "F8", "gap", "F9", "F10", "F11", "F12"],
            ["`", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=", "Bksp"],
            ["Tab", "q", "w", "e", "r", "t", "y", "u", "i", "o", "p", "[", "]", "\\"],
            ["Caps", "a", "s", "d", "f", "g", "h", "j", "k", "l", ";", "'", "Enter"],
            ["LShift", "z", "x", "c", "v", "b", "n", "m", ",", ".", "/", "RShift"],
            ["LCtrl", "Win", "LAlt", "Space", "RAlt", "Ctx", "RCtrl"]
        ]},
        { block: navBlock, rows: [
            ["Prt", "Scr", "Pse"],
            ["Ins", "Hm", "PgU"],
            ["Del", "End", "PgD"],
            ["gap", "gap", "gap"],
            ["gap", "↑", "gap"],
            ["←", "↓", "→"]
        ]},
        { block: numpadBlock, rows: [
            ["gap", "gap", "gap", "gap"],
            ["Num", "n/", "n*", "n-"],
            ["n7", "n8", "n9", "n+"],
            ["n4", "n5", "n6", "v-span"],
            ["n1", "n2", "n3", "nent"],
            ["n0", "n.", "v-span", "v-span"]
        ]}
    ];

    layout.forEach(item => {
        item.rows.forEach(row => {
            row.forEach(key => {
                if (key === "gap") {
                    const gap = document.createElement('div');
                    gap.className = "key-gap";
                    item.block.appendChild(gap);
                } else if (key !== "v-span") {
                    const keyEl = document.createElement('div');
                    keyEl.className = "key";
                    if (key === "↑") keyEl.dataset.key = "up";
                    else if (key === "←") keyEl.dataset.key = "left";
                    else if (key === "↓") keyEl.dataset.key = "down";
                    else if (key === "→") keyEl.dataset.key = "right";
                    else keyEl.dataset.key = key;

                    let label = key;
                    if (key.startsWith('n') && key.length > 1) {
                        label = key === "nent" ? "Ent" : key.substring(1);
                    }
                    keyEl.innerText = label;
                    const tipName = (key.startsWith('n') && key.length > 1)
                        ? `Numpad ${key === "nent" ? "Enter" : key.substring(1)}`
                        : key;
                    keyEl.title = `Click to add or remove '${tipName}'`;

                    if (key === "Bksp" || key === "Enter" || key === "LShift" || key === "RShift") keyEl.classList.add('sp3');
                    if (["Tab", "\\", "Caps", "LCtrl", "Win", "LAlt", "RAlt", "Ctx", "RCtrl", "n0"].includes(key)) keyEl.classList.add('sp2');
                    if (key === "Space") keyEl.classList.add('sp4');
                    if (key === "n+" || key === "nent") keyEl.classList.add('v-span');

                    keyEl.onclick = () => toggleModalKey(keyEl.dataset.key);
                    item.block.appendChild(keyEl);
                }
            });
        });
    });
}

function openKeyboardModal(slotKey) {
    if (slotKey === 'toggle' && isSlotBound('press')) return;
    if (slotKey === 'press' && isSlotBound('toggle')) return;
    activeModalSlot = slotKey;
    const slot = slotObj(slotKey);
    modalSequence = (slot.bind_type === "custom" && slot.key) ? splitKeySequence(slot.key) : [];
    modalShift = modalSequence.includes("LShift") || modalSequence.includes("RShift");
    modalCaps = modalSequence.includes("Caps");

    const title = document.getElementById('kb-modal-title');
    if (title) title.innerText = `Custom Key — ${SLOT_LABELS[slotKey]}`;
    updateModalKeyboardVisuals();
    document.getElementById('keyboard-modal').classList.add('active');
}

function closeKeyboardModal() {
    document.getElementById('keyboard-modal').classList.remove('active');
    activeModalSlot = null;
}

function toggleModalKey(key) {
    const idx = modalSequence.indexOf(key);
    if (idx === -1 && modalSequence.length >= 10) {
        const disp = document.getElementById('modal-key-display');
        if (disp) {
            disp.classList.add('pulse-limit');
            setTimeout(() => disp.classList.remove('pulse-limit'), 900);
        }
        return;
    }
    if (idx > -1) modalSequence.splice(idx, 1);
    else modalSequence.push(key);

    modalShift = modalSequence.includes("LShift") || modalSequence.includes("RShift");
    modalCaps = modalSequence.includes("Caps");
    updateModalKeyboardVisuals();
}

function updateModalKeyboardVisuals() {
    document.querySelectorAll('#keyboard-modal .key').forEach(el => {
        const k = el.dataset.key;
        el.classList.toggle('active', modalSequence.includes(k));
        if (k && k.length === 1 && k >= 'a' && k <= 'z') {
            el.innerText = (modalShift !== modalCaps) ? k.toUpperCase() : k.toLowerCase();
        }
    });

    const display = document.getElementById('modal-key-display');
    if (!display) return;
    display.innerHTML = "";
    let rShift = false;
    let rCaps = false;
    modalSequence.forEach((key, i) => {
        if (key === "LShift" || key === "RShift") rShift = !rShift;
        if (key === "Caps") rCaps = !rCaps;
        let label = key;
        if (key.length === 1 && key >= 'a' && key <= 'z') {
            label = (rShift !== rCaps) ? key.toUpperCase() : key;
        } else if (key.startsWith('n') && key.length > 1) {
            label = key === "nent" ? "Ent" : key.substring(1);
        } else if (key === "MouseX_Right") label = "X+";
        else if (key === "MouseX_Left") label = "X-";
        else if (key === "MouseY_Up") label = "Y+";
        else if (key === "MouseY_Down") label = "Y-";
        const cap = document.createElement('span');
        cap.className = "key-cap";
        cap.innerText = label;
        display.appendChild(cap);
        if (i < modalSequence.length - 1) {
            const plus = document.createElement('span');
            plus.className = "plus-separator";
            plus.innerText = "+";
            display.appendChild(plus);
        }
    });
}

function applyKeyboardModal() {
    if (!activeModalSlot) return;
    const slot = slotObj(activeModalSlot);
    const seqStr = modalSequence.join('+');
    if (!seqStr) {
        slot.bind_type = "none";
        slot.key = "";
        slot.action_id = "";
    } else {
        slot.bind_type = "custom";
        slot.key = seqStr;
        slot.action_id = "";
    }
    const targetName = activeModalSlot;
    closeKeyboardModal();
    renderAllSlots();
    saveDialSettings(`Set ${targetName} -> custom:'${seqStr || "NONE"}' (mode=${slot.hold_mode})`);
}

/* =========================================================================
   MODAL 2: STAR CITIZEN ACTION PICKER
   ========================================================================= */
function populateModalCategories() {
    const sel = document.getElementById('modal-category-filter');
    if (!sel || !window.SC_ACTIONS || sel.options.length > 1) return;
    const cats = [...new Set(window.SC_ACTIONS.map(a => a.cat))];
    cats.forEach(cat => {
        const opt = document.createElement('option');
        opt.value = cat;
        opt.innerText = cat;
        sel.appendChild(opt);
    });
}

function openCitizenModal(slotKey) {
    if (slotKey === 'toggle' && isSlotBound('press')) return;
    if (slotKey === 'press' && isSlotBound('toggle')) return;
    activeModalSlot = slotKey;
    const slot = slotObj(slotKey);
    modalSelectedAction = (slot.bind_type === "citizen") ? slot.action_id : "";

    const title = document.getElementById('cz-modal-title');
    if (title) title.innerText = `Citizen Action — ${SLOT_LABELS[slotKey]}`;
    const search = document.getElementById('modal-action-search');
    if (search) search.value = "";
    const cat = document.getElementById('modal-category-filter');
    if (cat) cat.value = "ALL";

    renderCitizenModalList();
    document.getElementById('citizen-modal').classList.add('active');
}

function closeCitizenModal() {
    document.getElementById('citizen-modal').classList.remove('active');
    activeModalSlot = null;
}

function renderCitizenModalList() {
    const list = document.getElementById('modal-action-list');
    if (!list || !window.SC_ACTIONS) return;
    const q = (document.getElementById('modal-action-search')?.value || "").toLowerCase();
    const cat = document.getElementById('modal-category-filter')?.value || "ALL";

    const filtered = window.SC_ACTIONS.filter(a => {
        const mSearch = a.name.toLowerCase().includes(q) || a.id.toLowerCase().includes(q);
        const mCat = cat === "ALL" || a.cat === cat;
        return mSearch && mCat;
    });

    list.innerHTML = "";
    if (filtered.length === 0) {
        list.innerHTML = '<div style="text-align:center; padding:16px; opacity:0.55; font-size:11px;">No matching actions.</div>';
        return;
    }

    let lastCat = "";
    filtered.forEach(action => {
        if (action.cat !== lastCat && cat === "ALL") {
            const h = document.createElement('div');
            h.className = 'category-header';
            h.innerText = action.cat;
            list.appendChild(h);
            lastCat = action.cat;
        }
        const div = document.createElement('div');
        div.className = `action-item ${modalSelectedAction === action.id ? 'active' : ''}`;
        const key = resolvedBinds[action.id] || "NONE";
        const displayKey = key === "NONE" ? "NONE" : formatKeySequenceLabel(key);
        div.title = `${action.name} (${action.id}) — Keybind: ${displayKey}`;
        div.innerHTML = `
            <div style="display:flex; flex-direction:column; gap:1px; min-width:0; overflow:hidden;">
                <span style="font-weight:bold; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">${escapeHtmlDial(action.name)}</span>
                <span style="font-size:10px; color:var(--od-text-muted); font-family:'Consolas', monospace; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">${escapeHtmlDial(action.id)}</span>
            </div>
            <div class="${key !== "NONE" ? 'res-key-highlight' : 'res-key-none'}">${escapeHtmlDial(displayKey)}</div>
        `;
        div.onclick = () => {
            modalSelectedAction = action.id;
            renderCitizenModalList();
        };
        list.appendChild(div);
    });
}

function applyCitizenModal() {
    if (!activeModalSlot || !modalSelectedAction) return;
    const slot = slotObj(activeModalSlot);
    slot.bind_type = "citizen";
    slot.action_id = modalSelectedAction;
    slot.key = "";
    const targetName = activeModalSlot;
    const chosenId = modalSelectedAction;
    closeCitizenModal();
    renderAllSlots();
    saveDialSettings(`Set ${targetName} -> citizen:'${chosenId}' (resolved='${resolvedBinds[chosenId] || "NONE"}', mode=${slot.hold_mode})`);
}

function escapeHtmlDial(str) {
    return String(str || "")
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;");
}

function formatKeySequenceLabel(rawSeq) {
    return splitKeySequence(rawSeq).map(tok => {
        if (tok === "nent") return "NumEnt";
        if (tok.startsWith("n") && tok.length > 1) return "Num" + tok.slice(1);
        return tok;
    }).join("+");
}

// Fade background when Settings overlay is open
window.onSettingsOpened = () => {
    const el = document.querySelector('.dial-slots-list');
    if (el) el.style.opacity = '0.1';
};
window.onSettingsClosed = () => {
    const el = document.querySelector('.dial-slots-list');
    if (el) el.style.opacity = '1';
};
