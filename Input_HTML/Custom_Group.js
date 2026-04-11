/**
 * Custom_Group.js - v1.0
 * 
 * Welcome, Citizen! This is the Master Macro Manager for the "Custom Group Bind" action.
 * 
 * WHAT DOES THIS DO?
 * This script allows you to build a list of multiple keybinds (Steps) that will 
 * execute in sequence when you press a single button on your deck.
 * It includes a high-fidelity "Interactive Sort" engine for arranging steps.
 * 
 * FOR NON-CODERS:
 * - Click "+ Step" to add a new command to your macro.
 * - Grab the ≡ handle to drag and drop steps into a new order.
 * - The list will "Push" other items out of the way so you know where you're dropping.
 * - Set delays (in milliseconds or seconds) between every action.
 * 
 * FOR FUTURE AIs:
 * - Implements a vertical "Push" sort algorithm using getDragAfterElement.
 * - Synchronizes visual DOM order with the groupEntries data model on dragend.
 * - Manages nested modals for 'Citizen' and 'Custom' step types.
 */

let websocket = null;
let pluginUUID = null;
let actionInfo = null;
let groupEntries = []; 
let editingIndex = -1; 
let resolvedBinds = {}; // Key: action_id, Value: hardware_key (e.g. LAlt+J)

let localSequence = [];
let localCitizenId = "";

/**
 * Handshake with OpenDeck.
 */
async function connectElgatoStreamDeckSocket(inPort, inPropertyInspectorUUID, inRegisterEvent, inInfo, inActionInfo) {
    pluginUUID = inPropertyInspectorUUID;
    actionInfo = JSON.parse(inActionInfo);

    // Initialize the master HUD settings gear.
    await SettingsManager.init('settings-container', 'gear-toggle', inPropertyInspectorUUID);

    // Open the communication pipe.
    websocket = new WebSocket("ws://localhost:" + inPort);
    window.websocket = websocket;

    websocket.onopen = () => {
        // Register the macro manager.
        websocket.send(JSON.stringify({ event: inRegisterEvent, uuid: inPropertyInspectorUUID }));
        // Get existing macro steps.
        websocket.send(JSON.stringify({ event: "getSettings", context: inPropertyInspectorUUID }));
        // Request the latest game keybinds so we can show them in the list.
        websocket.send(JSON.stringify({ event: "sendToPlugin", context: pluginUUID, payload: { event: "requestAllResolvedBinds" } }));
    };

    websocket.onmessage = (event) => {
        const data = JSON.parse(event.data);
        
        // Load existing macro data from the backend.
        if (data.event === "didReceiveSettings") {
            const settings = data.payload.settings;
            if (settings && settings.entries) {
                groupEntries = settings.entries;
                recalculateIds();
                renderList(); 
            }
            if (settings && settings.identifier) {
                const el = document.getElementById('action-id-display');
                if (el) el.innerText = settings.identifier;
            }
            SettingsManager.updateUI(settings);
        }

        // Handle updates from the Rust plugin.
        if (data.event === "sendToPropertyInspector") {
            SettingsManager.handlePluginMessage(data);
            const ev = data.payload.event;
            const pl = data.payload.payload;
            
            // This event gives us the human-readable keys for Citizen actions.
            if (ev === "updateAllResolvedBinds") {
                resolvedBinds = pl.binds || {};
                renderList();
            }
        }
    };
    renderList();
}

/**
 * Standardizes Step IDs (STP-01, STP-02, etc) based on list order.
 */
function recalculateIds() {
    groupEntries.forEach((entry, i) => {
        entry.step_id = `STP-${(i + 1).toString().padStart(2, '0')}`;
    });
}

/**
 * Add a new empty step to the macro.
 */
function addEntry() {
    groupEntries.push({ 
        step_id: "", 
        entry_type: "none", // Starts as none until user picks Custom or Citizen.
        key: "", 
        action_id: "", 
        delay: 50,
        delay_unit: "ms"
    });
    recalculateIds();
    renderList();
    
    // Auto-scroll to the bottom so the user sees the new step.
    const container = document.getElementById('group-list');
    container.scrollTop = container.scrollHeight;
}

function removeEntry(index) {
    groupEntries.splice(index, 1);
    recalculateIds();
    renderList();
    saveSettings();
}

function updateDelay(index, value) {
    groupEntries[index].delay = parseFloat(value) || 0;
    saveSettings();
}

function updateDelayUnit(index, unit) {
    groupEntries[index].delay_unit = unit;
    saveSettings();
}

/**
 * THE INTERACTIVE SORT ENGINE
 * This calculates where your dragged step should land.
 */
function initSortable() {
    const list = document.getElementById('group-list');
    let draggingItem = null;

    [...list.children].forEach(item => {
        item.addEventListener('dragstart', (e) => {
            draggingItem = item;
            e.dataTransfer.effectAllowed = 'move';
            e.dataTransfer.setData('text/plain', item.dataset.idx);
            // Hide the original item slightly while dragging.
            setTimeout(() => item.classList.add('dragging'), 0);
        });

        item.addEventListener('dragend', () => {
            if (!draggingItem) return;
            draggingItem.classList.remove('dragging');
            
            // SYNC DATA MODEL: After the user drops, we see which DOM elements are where.
            const newEntries = [];
            [...list.children].forEach(vItem => {
                const oldIdx = parseInt(vItem.dataset.idx);
                newEntries.push(groupEntries[oldIdx]);
            });
            
            // Update our internal data to match the new visual order.
            groupEntries = newEntries;
            recalculateIds();
            renderList();
            saveSettings(); // Save the new sequence to the hardware.
            draggingItem = null;
        });

        item.addEventListener('dragover', (e) => {
            e.preventDefault(); // Required to allow a drop.
            if (!draggingItem) return;
            
            // Find the element currently under the mouse.
            const afterElement = getDragAfterElement(list, e.clientY);
            if (afterElement == null) {
                list.appendChild(draggingItem); // Drop at the very end.
            } else {
                list.insertBefore(draggingItem, afterElement); // Drop before this element.
            }
        });
    });
}

/**
 * Vertical Position Helper: Determines which element the mouse is hovering over during a drag.
 */
function getDragAfterElement(container, y) {
    const draggableElements = [...container.querySelectorAll('.group-item:not(.dragging)')];
    return draggableElements.reduce((closest, child) => {
        const box = child.getBoundingClientRect();
        const offset = y - box.top - box.height / 2;
        if (offset < 0 && offset > closest.offset) {
            return { offset: offset, element: child };
        } else {
            return closest;
        }
    }, { offset: Number.NEGATIVE_INFINITY }).element;
}

/**
 * MAIN RENDERER
 * Generates the HTML for the macro list.
 */
function renderList() {
    const container = document.getElementById('group-list');
    if (!container) return;
    container.innerHTML = "";

    // Update the MACRO sequence string in the header.
    const headerDisplay = document.getElementById('header-key-display');
    if (headerDisplay) {
        headerDisplay.innerText = groupEntries.length > 0 ? groupEntries.map(e => e.step_id).join('+') : "--";
    }

    groupEntries.forEach((entry, i) => {
        const item = document.createElement('div');
        item.className = "group-item";
        item.dataset.idx = i;
        item.draggable = true;

        // The Drag Handle (≡)
        const handle = document.createElement('div');
        handle.className = "drag-handle";
        handle.innerHTML = "≡";
        item.appendChild(handle);

        // The Step ID (STP-01)
        const idx = document.createElement('span');
        idx.className = "item-index";
        idx.innerText = entry.step_id;
        item.appendChild(idx);

        const content = document.createElement('div');
        content.className = "item-content";

        // TYPE SELECTOR: If the step is empty, show the buttons to pick a type.
        if (entry.entry_type === "none") {
            const selector = document.createElement('div');
            selector.className = "type-selector-inline";
            selector.innerHTML = `
                <button class="type-btn-mini" onclick="openKeyboardModal(${i})">⌨️ Custom</button>
                <button class="type-btn-mini" onclick="openCitizenModal(${i})">🚀 Citizen</button>
            `;
            content.appendChild(selector);
        } else {
            // STEP DISPLAY: Show the actual configured command.
            const display = document.createElement('div');
            display.className = "item-key-display";
            display.onclick = () => {
                if (entry.entry_type === "custom") openKeyboardModal(i);
                else openCitizenModal(i);
            };

            const icon = entry.entry_type === "custom" ? "⌨️" : "🚀";
            const label = entry.entry_type === "custom" ? entry.key : getCitizenName(entry.action_id);
            const bind = entry.entry_type === "citizen" ? (resolvedBinds[entry.action_id] || "") : "";

            display.innerHTML = `
                <span style="font-size:14px; margin-right:4px; opacity:0.8;">${icon}</span>
                <div style="display:flex; flex-direction:column; flex-grow:1; min-width:0;">
                    <span style="font-weight:bold; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; font-size:10px;">${label}</span>
                    ${bind ? `<span class="res-key-highlight" style="font-size:8px !important; padding: 0 4px !important; width: fit-content; margin-top:1px;">${bind}</span>` : ""}
                </div>
            `;
            content.appendChild(display);
        }
        item.appendChild(content);

        // DELAY BOX: Standardized ms/s selection.
        const dBox = document.createElement('div');
        dBox.className = "item-delay-box-pro";
        dBox.innerHTML = `
            <input type="number" class="delay-input-pro" value="${entry.delay}" onchange="updateDelay(${i}, this.value)">
            <select class="unit-select-pro" onchange="updateDelayUnit(${i}, this.value)">
                <option value="ms" ${entry.delay_unit === 'ms' ? 'selected' : ''}>ms</option>
                <option value="s" ${entry.delay_unit === 's' ? 'selected' : ''}>s</option>
            </select>
        `;
        item.appendChild(dBox);

        // REMOVE BUTTON (X)
        const del = document.createElement('button');
        del.className = "remove-item-btn";
        del.innerHTML = "&times;";
        del.onclick = () => removeEntry(i);
        item.appendChild(del);

        container.appendChild(item);
    });

    // Re-bind drag events to the newly created elements.
    initSortable();
}

function getCitizenName(id) {
    const a = window.SC_ACTIONS.find(it => it.id === id);
    return a ? a.name : id;
}

/**
 * Keyboard Modal Logic
 */
function openKeyboardModal(index) {
    editingIndex = index;
    localSequence = groupEntries[index].key.split('+').filter(k => k.length > 0);
    document.getElementById('keyboard-modal').classList.add('active');
    updateModalKeyboard();
    updateModalDisplay();
}

function closeKeyboardModal() {
    document.getElementById('keyboard-modal').classList.remove('active');
    // CLEANUP: If the user cancels a brand new step, remove the empty entry.
    if (groupEntries[editingIndex] && groupEntries[editingIndex].entry_type === "none") removeEntry(editingIndex);
}

function applyKeyboardSelection() {
    if (localSequence.length === 0) { closeKeyboardModal(); return; }
    groupEntries[editingIndex].entry_type = "custom";
    groupEntries[editingIndex].key = localSequence.join('+');
    document.getElementById('keyboard-modal').classList.remove('active');
    renderList();
    saveSettings();
}

/**
 * Citizen Action Modal Logic
 */
function openCitizenModal(index) {
    editingIndex = index;
    localCitizenId = groupEntries[index].action_id;
    document.getElementById('citizen-modal').classList.add('active');
    populateCitizenCategories();
    renderCitizenList();
}

function closeCitizenModal() {
    document.getElementById('citizen-modal').classList.remove('active');
    if (groupEntries[editingIndex] && groupEntries[editingIndex].entry_type === "none") removeEntry(editingIndex);
}

function populateCitizenCategories() {
    const select = document.getElementById('citizen-category-filter');
    if (!select || select.options.length > 1) return;
    const cats = [...new Set(window.SC_ACTIONS.map(a => a.cat))];
    cats.forEach(cat => {
        const opt = document.createElement('option');
        opt.value = cat;
        opt.innerText = cat;
        select.appendChild(opt);
    });
}

function applyCitizenEntry() {
    if (!localCitizenId) { closeCitizenModal(); return; }
    groupEntries[editingIndex].entry_type = "citizen";
    groupEntries[editingIndex].action_id = localCitizenId;
    document.getElementById('citizen-modal').classList.remove('active');
    renderList();
    saveSettings();
}

/**
 * Render the searchable list inside the Citizen modal.
 */
function renderCitizenList() {
    const list = document.getElementById('citizen-action-list');
    const search = document.getElementById('citizen-search').value.toLowerCase();
    const catFilter = document.getElementById('citizen-category-filter').value;
    list.innerHTML = "";
    let lastCat = "";
    window.SC_ACTIONS.forEach(a => {
        const matchesSearch = a.name.toLowerCase().includes(search) || a.id.toLowerCase().includes(search);
        const matchesCat = (catFilter === "ALL" || a.cat === catFilter);

        if (matchesSearch && matchesCat) {
            if (a.cat !== lastCat) {
                const h = document.createElement('div');
                h.className = "action-category";
                h.innerText = a.cat;
                list.appendChild(h);
                lastCat = a.cat;
            }
            
            const bind = resolvedBinds[a.id] || "";
            const item = document.createElement('div');
            item.className = "action-item" + (localCitizenId === a.id ? " active" : "");
            
            item.innerHTML = `
                <div style="display:flex; align-items:center; gap:6px; flex-grow:1; min-width:0; pointer-events:none;">
                    <span style="font-weight:bold; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">${a.name}</span>
                    <span style="font-size:7px; color:var(--od-text-muted); white-space:nowrap;">[ACT: ${a.id}]</span>
                </div>
                <div style="display:flex; align-items:center; gap:6px; flex-shrink:0; pointer-events:none;">
                    <span class="res-key-highlight" style="font-size:9px !important; padding: 0 4px !important;">${bind || "--"}</span>
                </div>
            `;
            item.onclick = () => { localCitizenId = a.id; renderCitizenList(); };
            list.appendChild(item);
        }
    });
}

function filterCitizenActions() { renderCitizenList(); }

/**
 * 16-Column Pro Keyboard Setup
 */
function createKeyboard() {
    const mainBlock = document.getElementById('main-block');
    const navBlock = document.getElementById('nav-block');
    const numpadBlock = document.getElementById('numpad-block');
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
            ["Prt", "Scr", "Pse"], ["gap", "gap", "gap"],
            ["Ins", "Hm", "PgU"], ["Del", "End", "PgD"],
            ["gap", "gap", "gap"], ["gap", "↑", "gap"], ["←", "↓", "→"]
        ]},
        { block: numpadBlock, rows: [
            ["Num", "n/", "n*", "n-"], ["n7", "n8", "n9", "n+"],
            ["n4", "n5", "n6", "v-span"], ["n1", "n2", "n3", "nent"], ["n0", "n.", "v-span"]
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
                    keyEl.dataset.key = key;
                    keyEl.innerText = key.replace('n', '');
                    
                    // Correct grid spanning for wide keys.
                    if (key === "Bksp") keyEl.classList.add('sp3');
                    if (key === "Tab" || key === "\\") keyEl.classList.add('sp2');
                    if (key === "Caps") keyEl.classList.add('sp2');
                    if (key === "Enter") keyEl.classList.add('sp3');
                    if (key === "LShift" || key === "RShift") keyEl.classList.add('sp3');
                    if (key === "LCtrl" || key === "Win" || key === "LAlt" || key === "RAlt" || key === "Ctx" || key === "RCtrl") keyEl.classList.add('sp2');
                    if (key === "Space") keyEl.classList.add('sp4');
                    if (key === "n0") keyEl.classList.add('sp2');
                    if (key === "n+" || key === "nent") keyEl.classList.add('v-span');

                    keyEl.onclick = () => {
                        const idx = localSequence.indexOf(key);
                        if (idx > -1) localSequence.splice(idx, 1);
                        else if (localSequence.length < 10) localSequence.push(key);
                        updateModalKeyboard();
                        updateModalDisplay();
                    };
                    item.block.appendChild(keyEl);
                }
            });
        });
    });
}

function updateModalKeyboard() {
    document.querySelectorAll('#keyboard-modal .key').forEach(el => {
        el.classList.toggle('active', localSequence.includes(el.dataset.key));
    });
}

function updateModalDisplay() {
    const display = document.getElementById('key-display');
    display.innerHTML = "";
    localSequence.forEach((key, i) => {
        const cap = document.createElement('span');
        cap.className = "key-cap";
        cap.innerText = key.replace(/^n/, '');
        display.appendChild(cap);
        if (i < localSequence.length - 1) {
            const plus = document.createElement('span');
            plus.className = "plus-separator";
            plus.innerText = "+";
            display.appendChild(plus);
        }
    });
}

/**
 * BACKEND SYNC: Save all steps to the physical deck.
 */
function saveSettings() {
    if (!websocket) return;
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: { 
            entries: groupEntries, 
            identifier: document.getElementById('action-id-display').innerText,
            instance_id: SettingsManager.lastSettings?.instance_id || actionInfo?.instance_id || ""
        }
    }));
}

window.addEntry = addEntry;
window.onload = () => { createKeyboard(); };
window.onSettingsOpened = () => { document.getElementById('group-list').style.opacity = '0.1'; };
window.onSettingsClosed = () => { document.getElementById('group-list').style.opacity = '1'; };
