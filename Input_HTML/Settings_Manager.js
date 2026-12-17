/**
 * Settings_Manager.js — Shared Dual-Tab Studio Chrome, Icon Appearance & Settings Manager
 *
 * FOR HUMANS (NO CODING REQUIRED):
 * Powers the unified interface across all 9 Linux Citizen actions:
 *   - Top Dual-Tab bar (`Action` | `Appearance`) + live 34x34 Key Preview + Pin-to-Slot toggle
 *   - 8-tab Settings Studio overlay (`Slot`, `Global`, `Key Map`, `Perms`, `Deps`, `Flatpak`, `Logs`, `About`)
 *   - Drag-and-drop custom icon uploads, native XDG Portal image picker, and OLED icon restore
 *   - Seamless iframe hosting when an action is plugged into a virtual Page Navigator slot
 *
 * FOR FUTURE AIs:
 * - ALWAYS merge from `SettingsManager.lastSettings` when calling `setSettings` in any PI so
 *   `img_default`, `img_pressed`, `img_toggle`, and `instance_id` are never wiped.
 * - `updateUI(settings)` replaces `lastSettings` cleanly on full snapshots (fixing stale-field bleed
 *   on Deck Map swaps) while propagating settings to hosted iframes and Settings tabs.
 */

const LC_HOSTED_UUID_MAP = {
    citizen: "com.linuxcitizen.starcitizen.CitizenKey",
    custom: "com.linuxcitizen.starcitizen.CustomKey",
    group: "com.linuxcitizen.starcitizen.CustomGroupBind",
    stats: "com.linuxcitizen.starcitizen.Statistics",
    start_game: "com.linuxcitizen.starcitizen.StartGame",
    task_kill: "com.linuxcitizen.starcitizen.TaskKill"
};

const _lcParams = new URLSearchParams(window.location.search);
const _lcIsHosted = _lcParams.get('hosted') === '1' && window.parent && window.parent !== window;
const _lcIsOverride = _lcParams.get('override') === '1' && window.parent && window.parent !== window;
const _lcHostedActionKey = _lcIsOverride ? '__override__' : (_lcParams.get('action') || '');
const _lcHostedUUID = _lcParams.get('uuid') || (_lcIsOverride ? 'override' : 'hosted');
const _lcDecodedPath = (() => {
    try { return decodeURIComponent(window.location.pathname || ''); }
    catch (_) { return window.location.pathname || ''; }
})();
const _lcPageFile = (_lcDecodedPath.replace(/\\/g, '/').split('/').pop() || '').toLowerCase();
const _lcSupportsVirtualMorph = !_lcIsHosted && !_lcIsOverride && [
    'citizen_key.html',
    'custom_key.html',
    'custom_group.html',
    'statistics.html',
    'start_game.html',
    'task_kill.html'
].includes(_lcPageFile);

const SettingsManager = {
    isHosted: _lcIsHosted,
    isOverride: _lcIsOverride,
    supportsVirtualMorph: _lcSupportsVirtualMorph,
    hostedActionKey: _lcHostedActionKey,
    containerId: null,
    gearId: null,
    pluginUUID: null,
    isOpen: false,
    activeTab: 'Local',
    lastSettings: {}, // Store as object for merging
    resolvedBinds: {}, // Store resolved binds for the Local tab
    cachedPluginLogs: {}, // Cache logs and size for instant tab switching
    scanLogs: [], // Cache scan logs for permissions/dependencies
    activePageInfo: null, // Live virtual page state from Rust backend
    studioTab: 'action', // Dual-Tab Studio active sub-tab: 'action' | 'appearance'
    studioSupportsIcons: false,
    _overrideActive: false,
    _overrideReady: false,
    _lastVirtualPageMsg: null,

    async init(containerId, gearId, uuid) {
        this.containerId = containerId;
        this.gearId = gearId;
        this.pluginUUID = uuid;

        if (this.isHosted) {
            document.documentElement.classList.add('lc-hosted-child');
            if (document.body) document.body.classList.add('lc-hosted-child');
        }

        const gear = document.getElementById(gearId);
        if (gear) gear.onclick = () => this.toggle();

        if (window.HUDIcons) window.HUDIcons.hydrate(document);
        this.initStudioShell();
        this.ensurePinButton();

        try {
            const container = document.getElementById(containerId);
            const resp = await fetch(`settings_template.html?cb=${Date.now()}`);
            if (resp.ok) {
                container.innerHTML = await resp.text();
                if (window.HUDIcons) window.HUDIcons.hydrate(container);
                this.switchTab('Local');
                this.updateTabAlerts();
            }
        } catch (e) { console.error("Settings Init Error:", e); }

        // Request initial binds + live virtual page + cached setup status so yellow "!" badges appear right away
        const requestInitialData = () => {
            if (window.websocket && window.websocket.readyState === 1) {
                if (!this._wsGlobalListenerAttached && typeof window.websocket.addEventListener === 'function') {
                    this._wsGlobalListenerAttached = true;
                    window.websocket.addEventListener('message', (ev) => {
                        try {
                            const parsed = JSON.parse(ev.data);
                            if (parsed && parsed.event === 'didReceiveGlobalSettings') {
                                this.globalSettings = parsed.payload?.settings || {};
                                if (this.supportsVirtualMorph && this._overrideActive) {
                                    this.postToVirtualOverride(parsed);
                                }
                            }
                        } catch (_) {}
                    });
                }
                this.sendMessageToPlugin("requestAllResolvedBinds");
                this.sendMessageToPlugin("requestVirtualPageState");
                this.sendMessageToPlugin("requestPathStatus");
                this.sendMessageToPlugin("requestPermissionsStatus");
                this.sendMessageToPlugin("requestDependencyStatus");
            } else {
                setTimeout(requestInitialData, 100);
            }
        };
        setTimeout(requestInitialData, 100);

        window.addEventListener('keydown', (e) => {
            if (e.key === 'Escape' && this.isOpen) this.toggle();
        });

        window.addEventListener('message', (event) => {
            if (!event.data) return;
            const data = event.data;

            // Bridge messages from an embedded `Page_Nav.html?override=1` chooser when a standalone
            // click-and-dragged button blanks out or morphs on another virtual page!
            if (this.supportsVirtualMorph && data.__lcHostMsg && data.actionKey === '__override__') {
                if (data.dir === 'childReady') {
                    this._overrideReady = true;
                    if (this._lastVirtualPageMsg) {
                        this.postToVirtualOverride(this._lastVirtualPageMsg);
                    }
                    if (this.globalSettings && Object.keys(this.globalSettings).length > 0) {
                        this.postToVirtualOverride({
                            event: "didReceiveGlobalSettings",
                            payload: { settings: this.globalSettings }
                        });
                    }
                    this.sendMessageToPlugin("requestVirtualPageState");
                    return;
                }
                if (data.dir === 'toParent') {
                    const msg = data.data;
                    if (!msg || typeof msg !== 'object') return;
                    if (msg.event === 'registerPropertyInspector' || msg.event === 'getSettings' || msg.event === 'setSettings') {
                        return;
                    }
                    if (msg.event === 'getGlobalSettings') {
                        if (this.globalSettings && Object.keys(this.globalSettings).length > 0) {
                            this.postToVirtualOverride({
                                event: "didReceiveGlobalSettings",
                                payload: { settings: this.globalSettings }
                            });
                        }
                        if (window.websocket && window.websocket.readyState === 1 && this.pluginUUID) {
                            window.websocket.send(JSON.stringify({ event: "getGlobalSettings", context: this.pluginUUID }));
                        }
                        return;
                    }
                    if (msg.event === 'setGlobalSettings') {
                        this.globalSettings = msg.payload || {};
                        if (window.websocket && window.websocket.readyState === 1 && this.pluginUUID) {
                            window.websocket.send(JSON.stringify({
                                event: "setGlobalSettings",
                                context: this.pluginUUID,
                                payload: msg.payload || {}
                            }));
                        }
                        return;
                    }
                    if (msg.event === 'setImage' || msg.event === 'sendToPlugin') {
                        if (window.websocket && window.websocket.readyState === 1 && this.pluginUUID) {
                            window.websocket.send(JSON.stringify({
                                event: msg.event,
                                context: this.pluginUUID,
                                payload: msg.payload || {}
                            }));
                        }
                        return;
                    }
                }
                return;
            }

            if (data.event === "logMessage") {
                this.logToPlugin(data.payload.message, data.payload.category || "NAV", data.payload.level || "INFO");
            }
            if (data.event === "requestInverseResolvedBinds") {
                const frames = document.querySelectorAll('.tab-iframe, #settings-frame');
                frames.forEach(frame => {
                    if (frame && frame.contentWindow) {
                        frame.contentWindow.postMessage({ event: "updateInverseResolvedBinds", payload: { inverse: this.inverseBinds || {} } }, "*");
                    }
                });
            }
            if (data.type === "globalSettingChanged") this.saveGlobal(data.key, data.value);
            if (data.event === "openFilePicker") this.sendMessageToPlugin("openFilePicker");
            if (data.event === "openFolderPicker") this.sendMessageToPlugin("openFolderPicker");
            if (data.event === "autoDiscoverScRoot") this.sendMessageToPlugin("autoDiscoverScRoot");
            if (data.event === "requestLogs") this.sendMessageToPlugin("requestLogs");
            if (data.event === "requestSupportBundle") this.sendMessageToPlugin("requestSupportBundle", data.payload || {});
            if (data.event === "deleteLog") this.sendMessageToPlugin("deleteLog");
            if (data.event === "requestAllResolvedBinds") this.sendMessageToPlugin("requestAllResolvedBinds");
            if (data.event === "requestReloadBinds") this.sendMessageToPlugin("requestReloadBinds");
            if (data.event === "requestGlobalActivity") this.sendMessageToPlugin("requestGlobalActivity");
            if (data.event === "requestPathStatus") this.sendMessageToPlugin("requestPathStatus", data.payload || {});
            if (data.event === "switchScChannel") {
                const ch = data.payload?.channel || "LIVE";
                this._pendingChannelSync = true;
                this.logToPlugin(`Switched Star Citizen channel -> ${ch}`, "CONFIG");
                this.sendMessageToPlugin("switchScChannel", { channel: ch });
            }
            if (data.event === "requestPermissionsStatus") this.sendMessageToPlugin("requestPermissionsStatus", data.payload || {});
            if (data.event === "requestPermissionsDetails") this.sendMessageToPlugin("requestPermissionsDetails", data.payload);
            if (data.event === "testUinputDriver") this.sendMessageToPlugin("testUinputDriver");
            if (data.event === "requestDependencyStatus") this.sendMessageToPlugin("requestDependencyStatus", data.payload || {});
            if (data.event === "requestDependencyDetails") this.sendMessageToPlugin("requestDependencyDetails", data.payload);
            if (data.event === "requestGlobalSettings") {
                if (this.globalSettings) {
                    const frames = document.querySelectorAll('.tab-iframe, #settings-frame');
                    frames.forEach(frame => {
                        if (frame && frame.contentWindow) {
                            frame.contentWindow.postMessage({ event: "updateGlobalSettings", payload: { settings: this.globalSettings } }, "*");
                        }
                    });
                }
            }
            
            if (data.event === "iframeReady") {
                this.propagateSettings();
                this.broadcastVisibility();
                
                // Also send scan logs and status
                const frames = document.querySelectorAll('.tab-iframe, #settings-frame');
                frames.forEach(frame => {
                    if (frame && frame.contentWindow) {
                        frame.contentWindow.postMessage({ event: "updateScanLogs", payload: { logs: this.scanLogs } }, "*");
                        // Only re-propagate cached permissions once a real scan has completed
                        // (prevents flashing false red "Missing Permissions" before the first scan!)
                        if (this.cachedPermissionsStatus && Object.keys(this.cachedPermissionsStatus).length > 0) {
                            frame.contentWindow.postMessage({ event: "updatePermissionsUI", payload: this.cachedPermissionsStatus }, "*");
                        }
                    }
                });
            }
        });
    },

    sendMessageToPlugin(eventName, payload = {}) {
        if (window.websocket) {
            window.websocket.send(JSON.stringify({
                event: "sendToPlugin",
                context: this.pluginUUID,
                payload: { event: eventName, payload: payload }
            }));
        }
    },

    /**
     * Sends a structured UI event to the Rust backend so it appears in Debug Log with a `[UI]` badge.
     *
     * FOR HUMANS: This lets you see what the settings window sent vs. what the Rust backend received.
     * FOR FUTURE AIs: Keep calls limited to real user interactions (never inside render/poll loops)
     * so `plugin.log` stays crisp and readable.
     */
    logToPlugin(msg, category = "NAV", level = "INFO") {
        if (window.websocket && window.websocket.readyState === 1) {
            this.sendMessageToPlugin("logMessage", { message: msg, category, level });
        }
    },

    toggle() {
        this.isOpen = !this.isOpen;
        const container = document.getElementById('settings-container');
        const gear = document.getElementById(this.gearId);
        const slotId = this.lastSettings?.identifier || "Plugin";

        if (this.isOpen) {
            if (container) container.classList.add('active');
            if (gear) gear.classList.add('settings-active');
            if (window.onSettingsOpened) window.onSettingsOpened();
            this.logToPlugin(`${slotId} opened Settings overlay (tab=${this.activeTab})`, "NAV");
            if (!this._settingsDataRequested) {
                this._settingsDataRequested = true;
                this.sendMessageToPlugin("requestLogs");
                this.sendMessageToPlugin("requestPathStatus");
                this.sendMessageToPlugin("requestDependencyStatus");
                this.sendMessageToPlugin("requestPermissionsStatus");
            }
            this.updateTabAlerts();
            this.propagateSettings();
        } else {
            if (container) container.classList.remove('active');
            if (gear) gear.classList.remove('settings-active');
            if (window.onSettingsClosed) window.onSettingsClosed();
            this.logToPlugin(`${slotId} closed Settings overlay`, "NAV");
        }

        // Notify tab iframes so background polling & DebugLog LIVE mode activate only when visible
        this.broadcastVisibility();
    },

    broadcastVisibility() {
        document.querySelectorAll('.tab-iframe, #settings-frame').forEach(frame => {
            if (frame && frame.contentWindow) {
                frame.contentWindow.postMessage({
                    event: "settingsVisibilityChanged",
                    payload: { open: this.isOpen, activeTab: this.activeTab }
                }, "*");
            }
        });
    },

    switchTab(tabId) {
        const prevTab = this.activeTab;
        this.activeTab = tabId;
        if (this.isOpen && prevTab !== tabId) {
            const slotId = this.lastSettings?.identifier || "Plugin";
            this.logToPlugin(`${slotId} switched Settings tab -> ${tabId}`, "NAV");
        }
        document.querySelectorAll('.tab-btn').forEach(btn => {
            btn.classList.toggle('active', btn.id === `btn-${tabId}` || btn.id === `id-btn-${tabId}`);
        });

        const container = document.getElementById('tabs-content-container');
        if (container) {
            document.querySelectorAll('.tab-iframe').forEach(f => f.style.display = 'none');
            let frame = document.getElementById(`frame-${tabId}`);
            if (!frame) {
                frame = document.createElement('iframe');
                frame.id = `frame-${tabId}`;
                frame.className = 'tab-iframe';
                frame.src = `tabs/${tabId}.html?cb=${Date.now()}`;
                frame.style.width = "100%";
                frame.style.height = "100%";
                frame.style.border = "none";
                container.appendChild(frame);
            }
            frame.style.display = 'block';
            this.propagateSettings();
            this.broadcastVisibility();
        } else {
            const frame = document.getElementById('settings-frame');
            if (frame) {
                frame.src = `tabs/${tabId}.html?cb=${Date.now()}`;
            }
        }
    },

    handlePluginMessage(data) {
        if (!data || !data.payload) return;
        
        let ev = data.payload.event;
        let pl = data.payload.payload;

        // If it's a direct settings object (no .event field), treat it as updateSettings
        if (ev === undefined && data.payload.instance_id !== undefined) {
            ev = "updateSettings";
            pl = data.payload;
        }

        // Forward live plugin responses cleanly into the embedded Page Navigator override iframe
        // whenever a blanked/morphed click-and-dragged standalone action is showing Page Nav choices!
        if (this.supportsVirtualMorph && this._overrideActive) {
            this.postToVirtualOverride(data);
        }

        if (ev === "didReceiveGlobalSettings") {
            this.globalSettings = pl.settings || {};
        }

        if (ev === "updatePathStatus" && pl) {
            if (!this.globalSettings) this.globalSettings = {};
            const chChanged = !!(pl.channel && this.globalSettings.sc_channel !== pl.channel);
            const pathChanged = !!(pl.path && this.globalSettings.actionmaps_path !== pl.path);
            if (pl.channel) this.globalSettings.sc_channel = pl.channel;
            if (pl.path) this.globalSettings.actionmaps_path = pl.path;
            if (pl.root) this.globalSettings.sc_root = pl.root;
            if ((chChanged || pathChanged) && this._pendingChannelSync && window.websocket && window.websocket.readyState === 1 && this.pluginUUID) {
                this._pendingChannelSync = false;
                window.websocket.send(JSON.stringify({
                    event: "setGlobalSettings",
                    context: this.pluginUUID,
                    payload: this.globalSettings
                }));
            }
            this.cachedPathStatus = pl;
            this.updateTabAlerts();
        }
        
        if (ev === "imagePickerResult" && pl && pl.data_uri) {
            this.applyIconFromDataUri(pl.type || "img_default", pl.data_uri, pl.filename || "icon", false);
            return;
        }

        if (ev === "restoreDefaultIconResult" && pl && pl.data_uri) {
            this.applyIconFromDataUri(pl.type || "img_default", pl.data_uri, "OLED Default", true);
            return;
        }

        if (ev === "imagePickerUnavailable" && pl) {
            this.triggerBrowserFileInput(pl.type || "img_default");
            return;
        }

        if (ev === "imagePickerError" && pl) {
            this.showPinToast(pl.message || "Could not load selected image file", true);
            return;
        }

        if (ev === "updateActiveVirtualPage" && pl) {
            this.activePageInfo = pl;
            this._lastVirtualPageMsg = data;
            if (typeof pl.pinned === "boolean") {
                this.lastSettings = { ...(this.lastSettings || {}), pinned_to_slot: pl.pinned };
            }
            // Authoritative backend detection: even if OpenDeck serves the Property Inspector via
            // an encoded or synthetic URL, Rust's `native_action_key` guarantees standalone keypad
            // actions always enable Page Navigator morphing when blanked on another virtual page!
            if (!this.isHosted && !this.isOverride && pl.native_action_key && pl.native_action_key !== 'page_nav') {
                this.supportsVirtualMorph = true;
                this.ensurePinButton();
            }
            this.updatePinAndPageUI();
            if (this.supportsVirtualMorph) {
                const shouldOverride = !!pl.is_blank_on_page || !!(pl.virtual_override && typeof pl.virtual_override === "object");
                if (shouldOverride) {
                    this.mountVirtualOverride(data);
                } else if (this._overrideActive) {
                    this.unmountVirtualOverride();
                }
            }
        }

        if (ev === "pinSlotResult" && pl) {
            this.lastSettings = { ...(this.lastSettings || {}), pinned_to_slot: !!pl.pinned };
            if (typeof window.lastSettings !== "undefined" && window.lastSettings) {
                window.lastSettings.pinned_to_slot = !!pl.pinned;
            }
            if (this.activePageInfo) {
                this.activePageInfo.slot_pinned = !!pl.pinned;
                if (!pl.pinned) this.activePageInfo.yielded_pinned_arrow = "";
            }
            this.updatePinAndPageUI();
            this.showPinToast(pl.message || (pl.pinned ? "PINNED: Locked across ALL pages" : "UNPINNED: Saved to current page"), !pl.ok);
            return;
        }

        if (ev === "updateAllResolvedBinds") {
            this.resolvedBinds = pl.binds || {};
            let inv = {};
            for (const [actionId, key] of Object.entries(this.resolvedBinds)) {
                if (inv[key]) inv[key] += `, ${actionId}`;
                else inv[key] = actionId;
            }
            this.inverseBinds = inv;
        }

        if (ev === "updateActionID" && pl && pl.identifier) {
            this.lastSettings = { ...(this.lastSettings || {}), identifier: pl.identifier };
            this.updateStudioAppearanceUI();
        }

        if (ev === "updateSettings" && pl) {
            this.lastSettings = { ...this.lastSettings, ...pl };
        }

        if (ev === "sendLogsToUI" && pl) {
            this.cachedPluginLogs = pl;
        }

        if (ev === "updatePermissionsUI") {
            this.cachedPermissionsStatus = pl;
            this.updateTabAlerts();
        }

        if (ev === "permissionsDetailsResult" && pl && pl.target) {
            if (!this.cachedPermissionsStatus) this.cachedPermissionsStatus = {};
            if (pl.target === "uinput_mod") this.cachedPermissionsStatus.uinput_module = !!pl.found;
            if (pl.target === "input_group") this.cachedPermissionsStatus.input_group = !!pl.found;
            if (pl.target === "udev_rules") this.cachedPermissionsStatus.udev_rules = !!pl.found;
            if (pl.target === "executable") this.cachedPermissionsStatus.executable = !!pl.found;
            this.updateTabAlerts();
        }

        if (ev === "updateDependencyStatus") {
            this.cachedDependencyStatus = pl;
            this.scanLogs = pl.logs || [];
            this.updateTabAlerts();
        }

        if (ev === "dependencyDetailsResult" && pl && pl.target) {
            if (!this.cachedDependencyStatus) this.cachedDependencyStatus = {};
            if (pl.target === "kdialog") this.cachedDependencyStatus.kdialog = !!pl.found;
            if (pl.target === "pactl") this.cachedDependencyStatus.pactl = !!pl.found;
            this.updateTabAlerts();
        }

        // Live broadcast the event to all active frames
        const frames = document.querySelectorAll('.tab-iframe, #settings-frame');
        frames.forEach(frame => {
            if (frame && frame.contentWindow) {
                frame.contentWindow.postMessage({ event: ev, payload: pl }, "*");
            }
        });

        // Only fully re-propagate cached settings if the base settings changed
        if (ev === "updateSettings" || ev === "didReceiveSettings" || ev === "didReceiveGlobalSettings") {
            this.propagateSettings();
        }
    },

    /**
     * Evaluates live Global path, Permissions, Dependencies, and Flatpak sandbox status and
     * toggles bright yellow "!" alert badges on any Settings tab (and the main Gear button)
     * that still needs user configuration for all features to work.
     */
    updateTabAlerts() {
        const setTabBadge = (btnId, needsAction, reason) => {
            const btn = document.getElementById(btnId);
            if (!btn) return;
            btn.classList.toggle('has-alert', !!needsAction);
            const base = btn.getAttribute('data-base-title') || btn.title;
            btn.title = needsAction ? `[!] ${reason} — ${base}` : base;
        };

        const alerts = [];

        // 1. Global tab: needs Install Root & actionmaps.xml configured
        let globalAlert = false;
        if (this.cachedPathStatus) {
            const p = this.cachedPathStatus;
            globalAlert = !p.root_valid || !p.valid;
            if (globalAlert) {
                const missing = [];
                if (!p.root_valid) missing.push("Install Root");
                if (!p.valid) missing.push("actionmaps.xml");
                setTabBadge('btn-Global', true, `Setup needed: ${missing.join(' & ')}`);
                alerts.push("Global");
            } else {
                setTabBadge('btn-Global', false, "");
            }
        }

        // 2. Permissions tab: needs /dev/uinput, input group, udev rules, executable bit
        if (this.cachedPermissionsStatus) {
            const perm = this.cachedPermissionsStatus;
            const permAlert = !(perm.uinput_module && perm.input_group && perm.udev_rules && perm.executable);
            if (permAlert) {
                setTabBadge('id-btn-Permissions', true, "Setup needed: Missing Linux /dev/uinput or plugin permission");
                alerts.push("Permissions");
            } else {
                setTabBadge('id-btn-Permissions', false, "");
            }

            // 3. Flatpak tab: ONLY alerts when running inside Flatpak AND sandbox overrides aren't active yet
            const fpAlert = !!perm.is_flatpak && !(perm.flatpak_device_ok && perm.flatpak_host_ok);
            if (fpAlert) {
                setTabBadge('id-btn-Flatpak', true, "Flatpak detected: Grant device & host-bridge overrides");
                alerts.push("Flatpak");
            } else {
                setTabBadge('id-btn-Flatpak', false, "");
            }
        }

        // 4. Dependencies tab: needs file picker (XDG Portal/kdialog/zenity) & pactl (Volume Dial)
        if (this.cachedDependencyStatus) {
            const dep = this.cachedDependencyStatus;
            const depAlert = !(dep.kdialog && dep.pactl);
            if (depAlert) {
                setTabBadge('id-btn-Dependencies', true, "Setup needed: Missing File Selector or pactl (Audio Control)");
                alerts.push("Dependencies");
            } else {
                setTabBadge('id-btn-Dependencies', false, "");
            }
        }

        // 5. Main Gear button: yellow "!" indicator whenever any tab needs attention
        const gear = document.getElementById(this.gearId);
        if (gear) {
            if (!gear.getAttribute('data-base-title')) {
                gear.setAttribute('data-base-title', gear.title || "Open Plugin Settings");
            }
            const baseGearTitle = gear.getAttribute('data-base-title');
            if (alerts.length > 0) {
                gear.classList.add('has-alert');
                gear.title = `[!] Setup needed in: ${alerts.join(', ')} — ${baseGearTitle}`;
            } else {
                gear.classList.remove('has-alert');
                gear.title = baseGearTitle;
            }
        }
    },

    updateUI(settings) {
        if (!settings) return;
        // Replace cleanly on full OpenDeck/Rust settings snapshots so stale fields from a
        // previous slot state (after a Deck Map swap or page flip) never bleed into the new action!
        if (settings.instance_id !== undefined || settings.nav_mode !== undefined) {
            this.lastSettings = { ...settings };
        } else {
            this.lastSettings = { ...this.lastSettings, ...settings };
        }
        this.propagateSettings();
    },

    propagateSettings() {
        const settings = this.lastSettings || {};
        this.ensurePinButton();
        this.updatePinAndPageUI();
        this.updateStudioAppearanceUI();
        
        // Update Icon Picker Button States
        document.querySelectorAll('.icon-picker-btn').forEach(btn => {
            const clickAttr = btn.getAttribute('onclick');
            if (clickAttr) {
                const typeMatch = clickAttr.match(/'([^']+)'/);
                if (typeMatch && typeMatch[1]) {
                    const type = typeMatch[1];
                    if (settings[type] && settings[type].startsWith('data:image')) {
                        btn.classList.add('has-img');
                    } else {
                        btn.classList.remove('has-img');
                    }

                    // Keep hover tooltips helpful across every action so users always discover right-click Restore Default & Clear
                    if (type === 'img_default') {
                        btn.title = "Default (Idle) Icon — Click to pick, drag & drop image, or right-click to Restore Default / Clear";
                    } else if (type === 'img_pressed') {
                        btn.title = "Pressed Icon — Click to pick, drag & drop image, or right-click to Restore Default / Clear";
                    } else if (type === 'img_toggle') {
                        btn.title = "Toggle Icon — Click to pick, drag & drop image, or right-click to Clear";
                    }
                    
                    // ARCHITECTURE NOTE: Elgato CEF Security Bypass
                    // The standard Chromium Embedded Framework (CEF) used by the Elgato/OpenDeck software 
                    // blocks or restricts standard 'contextmenu' events. To bypass this security restriction 
                    // and allow right-click interactions, we attach natively via 'mousedown' and filter for 
                    // 'e.button === 2'. This ensures our custom context menu works despite CEF limitations.
                    btn.onmousedown = (e) => {
                        if (e.button !== 2) return; // Only process right-clicks
                        e.preventDefault();
                        e.stopPropagation();

                        const supportsDefaultRestore = (type === 'img_default' || type === 'img_pressed');
                        const hasImage = !!(this.lastSettings && this.lastSettings[type] && this.lastSettings[type].startsWith('data:image'));
                        if (!supportsDefaultRestore && !hasImage) {
                            return;
                        }
                        
                        let ctxMenu = document.getElementById('od-ctx-menu');
                        if (!ctxMenu) {
                            ctxMenu = document.createElement('div');
                            ctxMenu.id = 'od-ctx-menu';
                            document.body.appendChild(ctxMenu);
                            document.addEventListener('mousedown', (ev) => { 
                                if (!ev.target.closest('#od-ctx-menu')) {
                                    ctxMenu.style.display = 'none'; 
                                }
                            });
                        }

                        const itemsHtml = [];
                        const restoreIco = window.HUDIcons ? window.HUDIcons.svg('restore', 13) + ' ' : '';
                        const clearIco = window.HUDIcons ? window.HUDIcons.svg('cross', 13) + ' ' : '';
                        if (supportsDefaultRestore) {
                            itemsHtml.push(`<div class="ctx-item ctx-restore" id="ctx-restore-btn">${restoreIco}Restore Default Icon</div>`);
                        }
                        if (supportsDefaultRestore && hasImage) {
                            itemsHtml.push(`<div class="ctx-divider"></div>`);
                        }
                        if (hasImage) {
                            itemsHtml.push(`<div class="ctx-item ctx-clear" id="ctx-clear-btn">${clearIco}Clear Image</div>`);
                        }
                        ctxMenu.innerHTML = itemsHtml.join('');
                        ctxMenu.style.display = 'block';

                        // Clamp popup inside the narrow Property Inspector viewport so it never clips off-screen
                        const rect = ctxMenu.getBoundingClientRect();
                        const left = Math.max(6, Math.min(e.clientX, window.innerWidth - rect.width - 6));
                        const top = Math.max(6, Math.min(e.clientY, window.innerHeight - rect.height - 6));
                        ctxMenu.style.left = left + 'px';
                        ctxMenu.style.top = top + 'px';

                        const restoreBtn = document.getElementById('ctx-restore-btn');
                        if (restoreBtn) {
                            restoreBtn.onclick = () => {
                                ctxMenu.style.display = 'none';
                                this.restoreDefaultIcon(type);
                            };
                        }

                        const clearBtn = document.getElementById('ctx-clear-btn');
                        if (clearBtn) {
                            clearBtn.onclick = () => {
                                const newSettings = { ...(this.lastSettings || {}) };
                                const slotId = newSettings.identifier || "Action";
                                newSettings[type] = "";
                                if (type === 'img_default') newSettings.auto_default_icon = false;
                                if (type === 'img_pressed') newSettings.auto_pressed_icon = false;
                                
                                let state = 0;
                                if (type === 'img_pressed' || type === 'img_toggle') state = 1;
                                
                                if (window.websocket && window.websocket.readyState === 1 && this.pluginUUID) {
                                    this.logToPlugin(`${slotId} cleared custom icon '${type}' -> sent setImage("") & setSettings`, "ICON");
                                    window.websocket.send(JSON.stringify({
                                        event: "setImage",
                                        context: this.pluginUUID,
                                        payload: { image: "", target: 0, state: state }
                                    }));
                                    this.commitLocalSettings(newSettings);
                                    if (typeof window.lastSettings !== 'undefined') window.lastSettings = newSettings;
                                    this.lastSettings = newSettings;
                                    this.propagateSettings();
                                }
                                ctxMenu.style.display = 'none';
                            };
                        }
                    };
                    // Also disable the default context menu just in case it is allowed
                    btn.oncontextmenu = (e) => e.preventDefault();

                    // Drag-and-drop image support directly onto Default / Pressed / Toggle buttons!
                    btn.ondragover = (e) => {
                        e.preventDefault();
                        btn.style.filter = 'grayscale(0%) drop-shadow(0 0 6px #38bdf8)';
                        btn.style.transform = 'scale(1.2)';
                    };
                    btn.ondragleave = () => {
                        btn.style.filter = '';
                        btn.style.transform = '';
                    };
                    btn.ondrop = (e) => {
                        e.preventDefault();
                        btn.style.filter = '';
                        btn.style.transform = '';
                        const file = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
                        if (!file) return;
                        if (file.type && !file.type.startsWith('image/')) {
                            this.showPinToast("Please drop a valid image file (PNG, JPG, SVG, WebP, GIF)", true);
                            return;
                        }
                        const reader = new FileReader();
                        reader.onload = (ev) => {
                            this.applyIconFromDataUri(type, ev.target.result, file.name);
                        };
                        reader.readAsDataURL(file);
                    };
                }
            }
        });

        const frames = document.querySelectorAll('.tab-iframe, #settings-frame');
        frames.forEach(frame => {
            if (frame && frame.contentWindow) {
                frame.contentWindow.postMessage({ event: "didReceiveSettings", payload: { settings: this.lastSettings } }, "*");
                frame.contentWindow.postMessage({ event: "updateSettings", payload: this.lastSettings }, "*");
                frame.contentWindow.postMessage({ event: "updateAllResolvedBinds", payload: { binds: this.resolvedBinds } }, "*");
                frame.contentWindow.postMessage({ event: "updateInverseResolvedBinds", payload: { inverse: this.inverseBinds || {} } }, "*");
                frame.contentWindow.postMessage({ event: "updateGlobalSettings", payload: { settings: this.globalSettings || {} } }, "*");
                if (this.cachedPluginLogs !== undefined && this.cachedPluginLogs !== null) {
                    frame.contentWindow.postMessage({ event: "sendLogsToUI", payload: this.cachedPluginLogs }, "*");
                }
                if (this.scanLogs !== undefined && this.scanLogs !== null) {
                    frame.contentWindow.postMessage({ event: "updateScanLogs", payload: { logs: this.scanLogs } }, "*");
                }
                if (this.cachedPermissionsStatus !== undefined && this.cachedPermissionsStatus !== null) {
                    frame.contentWindow.postMessage({ event: "updatePermissionsUI", payload: this.cachedPermissionsStatus }, "*");
                }
                if (this.cachedDependencyStatus !== undefined && this.cachedDependencyStatus !== null) {
                    frame.contentWindow.postMessage({ event: "updateDependencyStatus", payload: this.cachedDependencyStatus }, "*");
                }
            }
        });
    },

    saveGlobal(key, value) {
        if (window.websocket && window.websocket.readyState === 1) {
            // Keep track of all global settings locally to prevent overwriting during partial updates
            if (!this.globalSettings) this.globalSettings = {};
            this.globalSettings[key] = value;
            this.logToPlugin(`Global setting updated: ${key}='${value}'`, "SETTINGS");

            window.websocket.send(JSON.stringify({
                event: "setGlobalSettings",
                context: this.pluginUUID,
                payload: this.globalSettings
            }));
        }
    },

    /**
     * Restores the built-in Style 5 OLED Default or Pressed icon for the current button/dial:
     * - On Citizen Key Bind with an active Star Citizen action: regenerates that exact action's
     *   OLED Minimal icon via `SCIconGenerator`.
     * - On all other actions (or an unassigned Citizen Key Bind): requests the bundled Style 5
     *   OLED Penguin PNG from the Rust backend (`restoreDefaultIcon`).
     */
    restoreDefaultIcon(type) {
        const cur = this.lastSettings || {};
        if (
            cur.action_id &&
            window.SCIconGenerator &&
            typeof window.SCIconGenerator.renderOledMinimalIcon === "function"
        ) {
            const actionObj = (window.SC_ACTIONS || []).find(a => a.id === cur.action_id) || {
                id: cur.action_id,
                name: cur.action_id,
                cat: ""
            };
            const uri = window.SCIconGenerator.renderOledMinimalIcon(actionObj, type === 'img_pressed');
            this.applyIconFromDataUri(type, uri, `OLED ${actionObj.name || cur.action_id}`, true);
            return;
        }
        if (
            cur.nav_mode &&
            cur.icon_key &&
            cur.icon_key !== 'penguin_book' &&
            window.SCIconGenerator &&
            typeof window.SCIconGenerator.renderPageNavIcon === "function"
        ) {
            const lbl = cur.label || cur.section_name || cur.nav_mode.toUpperCase();
            const uri = window.SCIconGenerator.renderPageNavIcon(cur.icon_key, lbl, type === 'img_pressed');
            this.applyIconFromDataUri(type, uri, `OLED ${lbl}`, true);
            return;
        }
        if (window.websocket && window.websocket.readyState === 1) {
            const payload = { type };
            if (this.isHosted && LC_HOSTED_UUID_MAP[this.hostedActionKey]) {
                payload.action_uuid = LC_HOSTED_UUID_MAP[this.hostedActionKey];
            }
            this.sendMessageToPlugin("restoreDefaultIcon", payload);
        }
    },

    /**
     * Resizes any data URI image to a crisp 144x144 PNG and persists it to OpenDeck + plugin settings
     * while preserving all other fields in `SettingsManager.lastSettings`.
     */
    applyIconFromDataUri(type, dataUri, filename = "icon", isAutoDefault = false) {
        const commitBase64 = (base64) => {
            if (window.websocket && window.websocket.readyState === 1 && this.pluginUUID) {
                const slotId = this.lastSettings?.identifier || "Action";
                const kb = (base64.length / 1024).toFixed(1);
                this.logToPlugin(
                    `${slotId} ${isAutoDefault ? "restored default" : "set custom"} icon '${type}' from '${filename}' (144x144 PNG, ${kb} KB) -> sent setImage & setSettings`,
                    "ICON"
                );
                let state = 0;
                if (type === 'img_pressed' || type === 'img_toggle') state = 1;

                window.websocket.send(JSON.stringify({
                    event: "setImage",
                    context: this.pluginUUID,
                    payload: {
                        image: base64,
                        target: 0,
                        state: state
                    }
                }));

                const newSettings = { ...(this.lastSettings || {}) };
                newSettings[type] = base64;
                if (type === 'img_default') newSettings.auto_default_icon = !!isAutoDefault;
                if (type === 'img_pressed') newSettings.auto_pressed_icon = !!isAutoDefault;
                this.commitLocalSettings(newSettings);

                if (typeof window.lastSettings !== 'undefined') window.lastSettings = newSettings;
                this.lastSettings = newSettings;
                this.propagateSettings();
            }
        };

        // Fast lossless path: our bundled OLED PNGs & canvas-generated icons are already 144x144 PNGs!
        if (isAutoDefault && dataUri && dataUri.startsWith('data:image/png;base64,')) {
            commitBase64(dataUri);
            return;
        }

        const img = new Image();
        img.onload = () => {
            const canvas = document.createElement('canvas');
            canvas.width = 144; canvas.height = 144;
            const ctx = canvas.getContext('2d');
            ctx.drawImage(img, 0, 0, 144, 144);
            commitBase64(canvas.toDataURL('image/png'));
        };
        img.onerror = () => {
            this.logToPlugin(`Failed to decode icon image '${filename}'`, "ICON", "ERROR");
            this.showPinToast(`Could not load image '${filename}'`, true);
        };
        img.src = dataUri;
    },

    /**
     * Browser `<input type="file">` fallback used only if no native Linux portal/dialog is installed.
     */
    triggerBrowserFileInput(type) {
        let input = document.getElementById('global-icon-picker');
        if (!input) {
            input = document.createElement('input');
            input.type = 'file';
            input.id = 'global-icon-picker';
            input.accept = 'image/png, image/jpeg, image/gif, image/webp, image/svg+xml';
            input.style.display = 'none';
            document.body.appendChild(input);
        }
        input.value = "";
        input.onchange = (e) => {
            const file = e.target.files[0];
            if (!file) return;
            const reader = new FileReader();
            reader.onload = (ev) => this.applyIconFromDataUri(type, ev.target.result, file.name);
            reader.readAsDataURL(file);
        };
        input.click();
    },

    /**
     * Opens the universal native Linux image picker (XDG Desktop Portal -> kdialog -> zenity -> yad)
     * via the Rust backend so Fedora, Flatpak, and Wayland users never get blocked by WebKitGTK's
     * `<input type="file">` quirks. Automatically falls back to browser file input if unavailable.
     */
    triggerIconPick(type) {
        if (window.websocket && window.websocket.readyState === 1) {
            this.sendMessageToPlugin("openImagePicker", { type });
        } else {
            this.triggerBrowserFileInput(type);
        }
    },

    /**
     * Resolves the bundled Style 5 OLED default icon path for the currently open Property Inspector
     * so the top-left WYSIWYG Stream Deck key thumbnail always looks alive and authentic.
     */
    getDefaultActionPreviewSrc() {
        const map = {
            "citizen_key.html": "../Default_Icons/OLED_CitizenKey_Default.png",
            "custom_key.html": "../Default_Icons/OLED_CustomKey_Default.png",
            "custom_group.html": "../Default_Icons/OLED_GroupBind_Default.png",
            "scrollwheeldial.html": "../Default_Icons/OLED_CustomDial_Default.png",
            "appvolumecontrol.html": "../Default_Icons/OLED_VolumeDial_Default.png",
            "start_game.html": "../Default_Icons/OLED_Start_Default.png",
            "task_kill.html": "../Default_Icons/OLED_End_Default.png",
            "page_nav.html": "../Default_Icons/OLED_PageNav_Default.png",
            "statistics.html": "../Default_Icons/Penguin_Statistics.png"
        };
        return map[_lcPageFile] || "../Default_Icons/Penguin_Icon.png";
    },

    /**
     * Upgrades every action's `.pro-header-row` into the Dual-Tab Studio Header:
     * - Left: Live 34×34 WYSIWYG Stream Deck key preview + Title + [Action | Appearance •] tabs
     * - Right: Active page pill + Pin toggle + Settings Gear
     * - Injects the spacious `#studio-appearance-panel` (Default / Pressed / Toggle drop cards)
     *   while preserving all existing DOM IDs (`#action-id-display`, `#header-key-display`, etc.).
     */
    initStudioShell() {
        const header = document.querySelector('.pro-header-row');
        const hudRoot = document.querySelector('.hud-container');
        if (!header || !hudRoot || header.classList.contains('studio-header-ready')) return;

        const titleGroup = header.querySelector('.title-group');
        const legacyInfo = header.querySelector('.active-info-group');
        const legacyIconBtns = Array.from(header.querySelectorAll('.icon-picker-btn'));
        this.studioSupportsIcons = legacyIconBtns.length > 0;

        // Grab action title text & optional warning icon cleanly
        let titleText = "Linux Citizen";
        let warnIcon = document.getElementById('title-warning-icon');
        if (titleGroup) {
            const spans = Array.from(titleGroup.children).filter(el => el.tagName === 'SPAN' && el.id !== 'title-warning-icon');
            if (spans.length > 0) titleText = spans[0].textContent.trim();
        }

        // Preserve legacy icon buttons & info tags inside a hidden compatibility node so zero scripts break
        const legacyBin = document.createElement('div');
        legacyBin.className = 'studio-legacy-hidden';
        if (legacyInfo) legacyBin.appendChild(legacyInfo);
        legacyIconBtns.forEach(b => legacyBin.appendChild(b));

        header.innerHTML = '';
        header.classList.add('studio-header-ready');

        const left = document.createElement('div');
        left.className = 'studio-hdr-left';

        const previewBtn = document.createElement('button');
        previewBtn.type = 'button';
        previewBtn.id = 'studio-key-preview';
        previewBtn.className = 'studio-key-preview';
        previewBtn.title = this.studioSupportsIcons
            ? 'Live Stream Deck Key Preview — Click to open Appearance tab'
            : 'Live Stream Deck Telemetry Key';
        previewBtn.innerHTML = `<img id="studio-key-preview-img" src="${this.getDefaultActionPreviewSrc()}" alt="Key Preview">`;
        if (this.studioSupportsIcons) {
            previewBtn.onclick = () => this.setStudioTab(this.studioTab === 'appearance' ? 'action' : 'appearance');
        }
        left.appendChild(previewBtn);

        const stack = document.createElement('div');
        stack.className = 'studio-title-stack';

        const titleLine = document.createElement('div');
        titleLine.className = 'studio-title-line';
        const titleSpan = document.createElement('span');
        titleSpan.className = 'studio-title-text';
        titleSpan.textContent = titleText;
        titleLine.appendChild(titleSpan);
        const idBadge = document.createElement('span');
        idBadge.id = 'studio-id-badge';
        idBadge.className = 'studio-id-badge';
        idBadge.title = 'Unique slot ID used in Debug Log & Slot tab';
        idBadge.textContent = '--';
        titleLine.appendChild(idBadge);
        if (warnIcon) titleLine.appendChild(warnIcon);
        stack.appendChild(titleLine);

        if (this.studioSupportsIcons) {
            const subtabs = document.createElement('div');
            subtabs.className = 'studio-subtabs';
            subtabs.innerHTML = `
                <button type="button" id="studio-tab-action" class="studio-subtab active" title="Configure what this key or dial does">Action</button>
                <button type="button" id="studio-tab-appearance" class="studio-subtab" title="Customize Default, Pressed, and Toggle Stream Deck icons (Upload, Drag &amp; Drop, Restore, Clear)">Appearance <i id="studio-app-dot" class="studio-app-dot"></i></button>
            `;
            stack.appendChild(subtabs);
            subtabs.querySelector('#studio-tab-action').onclick = () => this.setStudioTab('action');
            subtabs.querySelector('#studio-tab-appearance').onclick = () => this.setStudioTab('appearance');
        } else {
            const sub = document.createElement('span');
            sub.className = 'studio-subtitle';
            sub.textContent = 'Live Hardware & Game Telemetry';
            stack.appendChild(sub);
        }
        left.appendChild(stack);

        const right = document.createElement('div');
        right.className = 'studio-hdr-right';
        right.id = 'studio-hdr-right';

        // Move the existing #gear-toggle cleanly into the Studio Header right group
        const gear = document.getElementById(this.gearId);
        if (gear) right.appendChild(gear);

        header.appendChild(left);
        header.appendChild(right);
        header.appendChild(legacyBin);

        // Inject the spacious Appearance panel right below header (or below .page-bar on Page Navigator)
        if (this.studioSupportsIcons && !document.getElementById('studio-appearance-panel')) {
            const isVolume = (window.location.pathname || "").includes("AppVolumeControl");
            const panel = document.createElement('div');
            panel.id = 'studio-appearance-panel';

            const cards = [
                {
                    type: 'img_default',
                    title: isVolume ? 'Default (Unmuted)' : 'Default (Idle)',
                    sub: 'Shown at rest on deck',
                    canRestore: true
                },
                {
                    type: 'img_pressed',
                    title: 'Pressed (Held)',
                    sub: 'Shown while held down',
                    canRestore: true
                },
                {
                    type: 'img_toggle',
                    title: isVolume ? 'Toggle (Muted)' : 'Toggle (State 2)',
                    sub: isVolume ? 'Shown when muted' : 'Alternates on press',
                    canRestore: false
                }
            ];

            const icoUpload = window.HUDIcons ? window.HUDIcons.svg('upload', 11) : '';
            const icoRestore = window.HUDIcons ? window.HUDIcons.svg('restore', 11) : '';
            const icoTrash = window.HUDIcons ? window.HUDIcons.svg('cross', 11) : '';

            panel.innerHTML = `
                <div class="studio-app-intro">
                    <span><b>Stream Deck Key Icons</b> — Click any tile or drag &amp; drop a PNG/SVG/JPG directly onto a card.</span>
                </div>
                <div class="studio-icon-grid">
                    ${cards.map(c => `
                        <div class="studio-icon-card" data-slot-type="${c.type}">
                            <div class="studio-card-head">
                                <span class="studio-card-title">${c.title}</span>
                                <span class="studio-card-badge" id="studio-badge-${c.type}">Empty</span>
                            </div>
                            <div class="studio-drop-thumb" id="studio-thumb-${c.type}" title="Click to browse or drag &amp; drop an image">
                                <span>Drop / Click</span>
                            </div>
                            <div class="studio-card-sub">${c.sub}</div>
                            <div class="studio-card-actions">
                                <button type="button" class="studio-mini-btn primary" data-act="upload" data-type="${c.type}" title="Upload custom image">${icoUpload} Pick</button>
                                ${c.canRestore ? `<button type="button" class="studio-mini-btn" data-act="restore" data-type="${c.type}" title="Restore built-in Style 5 OLED icon">${icoRestore}</button>` : ''}
                                <button type="button" class="studio-mini-btn danger" id="studio-clr-${c.type}" data-act="clear" data-type="${c.type}" title="Clear this icon slot">${icoTrash}</button>
                            </div>
                        </div>
                    `).join('')}
                </div>
            `;

            const pageBar = hudRoot.querySelector(':scope > .page-bar');
            const anchor = pageBar || header;
            anchor.insertAdjacentElement('afterend', panel);

            // Wire Upload / Restore / Clear + full-card Drag & Drop
            panel.querySelectorAll('[data-act="upload"]').forEach(btn => {
                btn.onclick = () => this.triggerIconPick(btn.dataset.type);
            });
            panel.querySelectorAll('[data-act="restore"]').forEach(btn => {
                btn.onclick = () => this.restoreDefaultIcon(btn.dataset.type);
            });
            panel.querySelectorAll('[data-act="clear"]').forEach(btn => {
                btn.onclick = () => this.clearIconSlot(btn.dataset.type);
            });
            panel.querySelectorAll('.studio-icon-card').forEach(card => {
                const type = card.dataset.slotType;
                const thumb = card.querySelector('.studio-drop-thumb');
                if (thumb) thumb.onclick = () => this.triggerIconPick(type);
                card.ondragover = (e) => {
                    e.preventDefault();
                    card.classList.add('drag-over');
                };
                card.ondragleave = () => card.classList.remove('drag-over');
                card.ondrop = (e) => {
                    e.preventDefault();
                    card.classList.remove('drag-over');
                    const file = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
                    if (!file) return;
                    if (file.type && !file.type.startsWith('image/')) {
                        this.showPinToast("Please drop a valid image file (PNG, JPG, SVG, WebP, GIF)", true);
                        return;
                    }
                    const reader = new FileReader();
                    reader.onload = (ev) => this.applyIconFromDataUri(type, ev.target.result, file.name, false);
                    reader.readAsDataURL(file);
                };
            });
        }

        this.updateStudioAppearanceUI();
    },

    setStudioTab(tab) {
        if (!this.studioSupportsIcons) return;
        this.studioTab = (tab === 'appearance') ? 'appearance' : 'action';
        const hudRoot = document.querySelector('.hud-container');
        if (hudRoot) hudRoot.classList.toggle('studio-mode-appearance', this.studioTab === 'appearance');
        document.getElementById('studio-tab-action')?.classList.toggle('active', this.studioTab === 'action');
        document.getElementById('studio-tab-appearance')?.classList.toggle('active', this.studioTab === 'appearance');
        if (this.studioTab === 'appearance') this.updateStudioAppearanceUI();
    },

    /**
     * Persists settings for the active inspector: uses `setVirtualSlotOverride` when running
     * inside a morphed click-and-dragged slot (`Page_Nav.html?override=1`) so OpenDeck's native
     * Home settings on the parent dragged button are never clobbered!
     */
    commitLocalSettings(newSettings) {
        if (!window.websocket || window.websocket.readyState !== 1 || !this.pluginUUID) return;
        if (this.isOverride) {
            const payload = { ...newSettings, __lc_virtual_nav: true };
            this.sendMessageToPlugin("setVirtualSlotOverride", payload);
        } else {
            window.websocket.send(JSON.stringify({
                event: "setSettings",
                context: this.pluginUUID,
                payload: newSettings
            }));
        }
    },

    postToVirtualOverride(data) {
        const frame = document.getElementById('studio-override-frame');
        if (!frame || !frame.contentWindow || !this._overrideActive || !this._overrideReady) return;
        frame.contentWindow.postMessage({ __lcHostMsg: true, dir: 'toChild', data }, '*');
    },

    mountVirtualOverride(initialMsg) {
        if (!this.supportsVirtualMorph) return;
        let wrap = document.getElementById('studio-override-wrap');
        if (!wrap) {
            wrap = document.createElement('div');
            wrap.id = 'studio-override-wrap';
            wrap.innerHTML = `<iframe id="studio-override-frame" title="Page Navigator Slot Override"></iframe>`;
            document.body.appendChild(wrap);
        }
        const frame = document.getElementById('studio-override-frame');
        if (!this._overrideActive) {
            this._overrideActive = true;
            this._overrideReady = false;
            wrap.classList.add('active');
            const qs = new URLSearchParams({
                override: "1",
                uuid: this.pluginUUID || "override",
                v: "1130"
            });
            let targetUrl = `Page_Nav.html?${qs.toString()}`;
            try {
                targetUrl = new URL(targetUrl, window.location.href).href;
            } catch (_) {}
            const pgLabel = initialMsg?.payload?.payload?.active_page_display || "virtual page";
            this.logToPlugin(`Blanked slot -> opened Page Navigator choices on ${pgLabel}`, "PAGE");
            if (frame) frame.src = targetUrl;
        } else if (this._overrideReady && initialMsg) {
            this.postToVirtualOverride(initialMsg);
        }
    },

    unmountVirtualOverride() {
        this._overrideActive = false;
        this._overrideReady = false;
        const wrap = document.getElementById('studio-override-wrap');
        if (wrap) wrap.classList.remove('active');
        const frame = document.getElementById('studio-override-frame');
        if (frame && frame.src !== 'about:blank') {
            frame.src = 'about:blank';
        }
    },

    clearIconSlot(type) {
        const newSettings = { ...(this.lastSettings || {}) };
        const slotId = newSettings.identifier || "Action";
        newSettings[type] = "";
        if (type === 'img_default') newSettings.auto_default_icon = false;
        if (type === 'img_pressed') newSettings.auto_pressed_icon = false;

        const state = (type === 'img_pressed' || type === 'img_toggle') ? 1 : 0;
        if (window.websocket && window.websocket.readyState === 1 && this.pluginUUID) {
            this.logToPlugin(`${slotId} cleared custom icon '${type}' -> sent setImage("") & setSettings`, "ICON");
            window.websocket.send(JSON.stringify({
                event: "setImage",
                context: this.pluginUUID,
                payload: { image: "", target: 0, state: state }
            }));
            this.commitLocalSettings(newSettings);
            if (typeof window.lastSettings !== 'undefined') window.lastSettings = newSettings;
            this.lastSettings = newSettings;
            this.propagateSettings();
        }
    },

    updateStudioAppearanceUI() {
        const s = this.lastSettings || {};
        const idBadge = document.getElementById('studio-id-badge');
        if (idBadge) {
            const legacyId = document.getElementById('action-id-display')?.innerText?.trim() || '';
            const liveId = (s.identifier && String(s.identifier).trim()) || legacyId || '--';
            idBadge.textContent = liveId;
            idBadge.classList.toggle('has-id', liveId !== '--' && liveId !== '');
        }
        const previewImg = document.getElementById('studio-key-preview-img');
        if (previewImg) {
            const liveUri = (s.img_default && s.img_default.startsWith('data:image'))
                ? s.img_default
                : this.getDefaultActionPreviewSrc();
            if (previewImg.getAttribute('src') !== liveUri) previewImg.src = liveUri;
        }

        const hasAny = ['img_default', 'img_pressed', 'img_toggle'].some(
            k => s[k] && typeof s[k] === 'string' && s[k].startsWith('data:image')
        );
        document.getElementById('studio-app-dot')?.classList.toggle('has-icons', hasAny);

        const icoUpload = window.HUDIcons ? window.HUDIcons.svg('upload', 16) : '';
        ['img_default', 'img_pressed', 'img_toggle'].forEach(type => {
            const thumb = document.getElementById(`studio-thumb-${type}`);
            const badge = document.getElementById(`studio-badge-${type}`);
            const clrBtn = document.getElementById(`studio-clr-${type}`);
            const uri = (s[type] && typeof s[type] === 'string' && s[type].startsWith('data:image')) ? s[type] : '';

            if (thumb) {
                if (uri) {
                    thumb.classList.add('has-img');
                    thumb.innerHTML = `<img src="${uri}" alt="${type}">`;
                } else {
                    thumb.classList.remove('has-img');
                    thumb.innerHTML = `${icoUpload}<span>Drop / Pick</span>`;
                }
            }
            if (badge) {
                badge.classList.remove('is-auto', 'is-custom');
                if (!uri) {
                    badge.textContent = 'Empty';
                } else if ((type === 'img_default' && s.auto_default_icon) || (type === 'img_pressed' && s.auto_pressed_icon)) {
                    badge.textContent = 'OLED';
                    badge.classList.add('is-auto');
                } else {
                    badge.textContent = 'Custom';
                    badge.classList.add('is-custom');
                }
            }
            if (clrBtn) clrBtn.disabled = !uri;
        });
    },

    /**
     * Injects the universal title-bar Pin toggle button (0ms live in-plugin, ZERO OpenDeck
     * restarts!) and a compact active-page indicator pill across ALL 9 Linux Citizen actions.
     */
    ensurePinButton() {
        const studioRight = document.getElementById('studio-hdr-right');
        const gear = document.getElementById(this.gearId);

        if (!document.getElementById('pin-slot-btn')) {
            const pinBtn = document.createElement('button');
            pinBtn.id = 'pin-slot-btn';
            pinBtn.className = 'pin-slot-btn';
            pinBtn.innerHTML = window.HUDIcons ? window.HUDIcons.svg('pin', 13) : 'PIN';
            pinBtn.title = 'Pin to ALL Pages (OFF) — Click to lock this button/dial across every virtual page instantly';
            pinBtn.onclick = (e) => {
                e.preventDefault();
                e.stopPropagation();
                this.togglePinSlot();
            };

            if (studioRight) {
                studioRight.insertBefore(pinBtn, gear || null);
            } else {
                const titleGroup = document.querySelector('.title-group');
                if (titleGroup) titleGroup.insertBefore(pinBtn, titleGroup.firstChild);
            }
        }

        // Allow ANY standalone click-and-dragged keypad button to switch to Page Navigator choices
        // (Home / Next-Prev / Category / Another Action) on the current virtual page in 1 click!
        if (this.supportsVirtualMorph && !document.getElementById('studio-morph-btn')) {
            const morphBtn = document.createElement('button');
            morphBtn.type = 'button';
            morphBtn.id = 'studio-morph-btn';
            morphBtn.className = 'studio-morph-btn';
            morphBtn.innerHTML = `${window.HUDIcons ? window.HUDIcons.svg('page', 11) : ''}<span>Page Nav</span>`;
            morphBtn.title = 'Switch this slot to Page Navigator choices (Home, Next/Prev, Category, or another Action) on this virtual page';
            morphBtn.onclick = (e) => {
                e.preventDefault();
                e.stopPropagation();
                this.sendMessageToPlugin('clearVirtualSlot');
            };
            const pinEl = document.getElementById('pin-slot-btn');
            if (studioRight) {
                studioRight.insertBefore(morphBtn, pinEl || gear || null);
            }
        }

        // Show compact live virtual page pill on standalone actions (Page_Nav and hosted iframes
        // already show the full Page bar right above!)
        if (!this.isHosted && !this.isOverride && !document.getElementById('active-page-select') && !document.getElementById('active-page-pill')) {
            const target = studioRight || document.querySelector('.active-info-group');
            if (target) {
                const pill = document.createElement('div');
                pill.id = 'active-page-pill';
                pill.className = 'active-page-pill';
                pill.title = 'Current virtual page where this button/dial is saved';
                pill.textContent = 'Home';
                target.insertBefore(pill, target.firstChild);
            }
        }
    },

    updatePinAndPageUI() {
        const isYieldedArrow = !!(this.activePageInfo && this.activePageInfo.yielded_pinned_arrow);
        const slotPinned = !!(this.activePageInfo && this.activePageInfo.slot_pinned);
        const pinned = !!(this.lastSettings && this.lastSettings.pinned_to_slot) || isYieldedArrow || slotPinned;
        const btn = document.getElementById('pin-slot-btn');
        if (btn) {
            btn.classList.toggle('is-pinned', pinned);
            if (isYieldedArrow) {
                btn.title = 'PINNED Arrow (paused on this 1-page screen; returns automatically on 2+ pages) — Click to UNPIN';
            } else {
                btn.title = pinned
                    ? 'PINNED to ALL Pages — Click to unlock so this slot saves per virtual page'
                    : 'Pin to ALL Pages (OFF) — Click to lock this button/dial across every virtual page instantly';
            }
        }

        const pill = document.getElementById('active-page-pill');
        if (pill) {
            const pageLabel = (this.activePageInfo && this.activePageInfo.active_page_display)
                ? this.activePageInfo.active_page_display
                : 'Home';
            pill.classList.toggle('is-pinned', pinned);
            if (pinned) {
                const pinIco = window.HUDIcons ? window.HUDIcons.svg('pin', 11) + ' ' : '';
                pill.innerHTML = `${pinIco}ALL PAGES`;
                pill.title = `Pinned across ALL virtual pages (currently viewing: ${pageLabel})`;
            } else {
                pill.textContent = pageLabel;
                pill.title = `Saved to virtual page: ${pageLabel} (click Pin to lock across all pages)`;
            }
        }
    },

    togglePinSlot() {
        const cur = this.lastSettings || {};
        const isYieldedArrow = !!(this.activePageInfo && this.activePageInfo.yielded_pinned_arrow);
        const slotPinned = !!(this.activePageInfo && this.activePageInfo.slot_pinned);
        const currentlyPinned = !!(cur.pinned_to_slot || isYieldedArrow || slotPinned);
        const wantPin = !currentlyPinned;
        const newSettings = { ...cur, pinned_to_slot: wantPin };
        if (this.isOverride) newSettings.__lc_virtual_nav = true;
        this.lastSettings = newSettings;
        if (typeof window.lastSettings !== 'undefined') window.lastSettings = newSettings;
        if (this.activePageInfo) {
            this.activePageInfo.slot_pinned = wantPin;
            if (!wantPin) this.activePageInfo.yielded_pinned_arrow = "";
        }
        this.updatePinAndPageUI();

        const slotId = newSettings.identifier || 'Action';
        this.logToPlugin(`${slotId} title-bar pin toggled -> ${wantPin ? 'PINNED (all pages)' : 'UNPINNED (current page)'}`, 'PIN');

        if (window.websocket && window.websocket.readyState === 1 && this.pluginUUID) {
            if (!this.isOverride) {
                window.websocket.send(JSON.stringify({
                    event: 'setSettings',
                    context: this.pluginUUID,
                    payload: newSettings
                }));
            }
            this.sendMessageToPlugin('togglePinSlot', {
                pinned: wantPin,
                settings: newSettings
            });
        }
    },

    showPinToast(msg, isError = false) {
        let toast = document.getElementById('od-pin-toast');
        if (!toast) {
            toast = document.createElement('div');
            toast.id = 'od-pin-toast';
            document.body.appendChild(toast);
        }
        toast.textContent = msg;
        toast.classList.toggle('error', !!isError);
        toast.style.display = 'flex';
        clearTimeout(this._pinToastTimer);
        this._pinToastTimer = setTimeout(() => {
            toast.style.display = 'none';
        }, 2800);
    }
};

window.triggerIconPick = (type) => SettingsManager.triggerIconPick(type);

/**
 * Zero-Duplication Real Action Host Bridge (`?hosted=1`)
 *
 * FOR HUMANS (NO CODING REQUIRED):
 * When you plug any real Linux Citizen action (Citizen Keybind, Custom Keybind, Custom Group Bind,
 * Live Statistics, Start SC, or End SC) into a Page Navigator virtual page slot, Page Navigator
 * loads that REAL action's actual settings screen right inside the panel instead of maintaining a
 * duplicate knockoff UI.
 *
 * FOR FUTURE AIs:
 * - Intercepts `new WebSocket(...)` inside hosted iframes and tunnels OpenDeck messages over
 *   `window.postMessage` through the parent `Page_Nav.js` socket so OpenDeck never sees duplicate
 *   `registerPropertyInspector` connections for the same `pluginUUID`.
 * - Fires `connectElgatoStreamDeckSocket(...)` once the page's own action script has loaded.
 */
if (_lcIsHosted || _lcIsOverride) {
    let _activeHostedSocket = null;

    class HostedBridgeSocket {
        constructor(_url) {
            this.readyState = 1; // OPEN
            this.onopen = null;
            this.onmessage = null;
            this.onclose = null;
            this.onerror = null;
            this._listeners = { open: [], message: [], close: [], error: [] };
            _activeHostedSocket = this;

            setTimeout(() => {
                if (typeof this.onopen === 'function') this.onopen({});
                this._listeners.open.forEach(fn => fn({}));
                window.parent.postMessage({
                    __lcHostMsg: true,
                    dir: 'childReady',
                    actionKey: _lcHostedActionKey
                }, '*');
            }, 0);
        }

        addEventListener(type, fn) {
            if (this._listeners[type]) this._listeners[type].push(fn);
        }

        removeEventListener(type, fn) {
            if (this._listeners[type]) {
                this._listeners[type] = this._listeners[type].filter(f => f !== fn);
            }
        }

        send(raw) {
            let parsed = raw;
            try { parsed = JSON.parse(raw); } catch (_) {}
            window.parent.postMessage({
                __lcHostMsg: true,
                dir: 'toParent',
                actionKey: _lcHostedActionKey,
                data: parsed
            }, '*');
        }

        close() {
            this.readyState = 3;
            if (typeof this.onclose === 'function') this.onclose({});
            this._listeners.close.forEach(fn => fn({}));
        }
    }
    HostedBridgeSocket.CONNECTING = 0;
    HostedBridgeSocket.OPEN = 1;
    HostedBridgeSocket.CLOSING = 2;
    HostedBridgeSocket.CLOSED = 3;

    window.WebSocket = HostedBridgeSocket;

    window.addEventListener('message', (event) => {
        const msg = event.data;
        if (!msg || !msg.__lcHostMsg || msg.dir !== 'toChild') return;
        if (!_activeHostedSocket) return;
        const payloadEv = { data: JSON.stringify(msg.data) };
        if (typeof _activeHostedSocket.onmessage === 'function') {
            _activeHostedSocket.onmessage(payloadEv);
        }
        _activeHostedSocket._listeners.message.forEach(fn => fn(payloadEv));
    });

    const bootHostedPI = () => {
        setTimeout(() => {
            if (typeof window.connectElgatoStreamDeckSocket === 'function') {
                window.connectElgatoStreamDeckSocket(0, _lcHostedUUID, 'registerPropertyInspector', '{}', '{}');
            }
        }, 0);
    };
    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', bootHostedPI);
    } else {
        bootHostedPI();
    }
}
