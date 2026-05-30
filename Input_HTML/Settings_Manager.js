/**
 * Settings_Manager.js - v1.0 Fixes
 * 
 * Centralized manager for Global Settings, Logs, and Dependency Status.
 * Includes Settings Merging to ensure Local tab picks up all data bits.
 */

const SettingsManager = {
    containerId: null,
    gearId: null,
    pluginUUID: null,
    isOpen: false,
    activeTab: 'Local',
    lastSettings: {}, // Store as object for merging
    resolvedBinds: {}, // Store resolved binds for the Local tab
    cachedPluginLogs: {}, // Cache logs and size for instant tab switching
    scanLogs: [], // Cache scan logs for permissions/dependencies

    async init(containerId, gearId, uuid) {
        this.containerId = containerId;
        this.gearId = gearId;
        this.pluginUUID = uuid;

        const gear = document.getElementById(gearId);
        if (gear) gear.onclick = () => this.toggle();

        try {
            const container = document.getElementById(containerId);
            const resp = await fetch(`settings_template.html?cb=${Date.now()}`);
            if (resp.ok) {
                container.innerHTML = await resp.text();
                this.switchTab('Local');
            }
        } catch (e) { console.error("Settings Init Error:", e); }

        // Request initial binds, logs, and initial scan
        const requestInitialData = () => {
            if (window.websocket && window.websocket.readyState === 1) {
                this.logToPlugin("WebSocket successfully connected", "WebSocket");
                this.sendMessageToPlugin("requestAllResolvedBinds");
                this.sendMessageToPlugin("requestLogs");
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
            if (data.event === "logMessage") this.logToPlugin(data.payload.message, "UI-Tab");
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
            if (data.event === "requestLogs") this.sendMessageToPlugin("requestLogs");
            if (data.event === "deleteLog") this.sendMessageToPlugin("deleteLog");
            if (data.event === "requestAllResolvedBinds") this.sendMessageToPlugin("requestAllResolvedBinds");
            if (data.event === "requestReloadBinds") this.sendMessageToPlugin("requestReloadBinds");
            if (data.event === "requestGlobalActivity") this.sendMessageToPlugin("requestGlobalActivity");
            if (data.event === "requestPathStatus") this.sendMessageToPlugin("requestPathStatus");
            if (data.event === "requestPermissionsStatus") this.sendMessageToPlugin("requestPermissionsStatus");
            if (data.event === "requestPermissionsDetails") this.sendMessageToPlugin("requestPermissionsDetails", data.payload);
            if (data.event === "requestDependencyStatus") this.sendMessageToPlugin("requestDependencyStatus");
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
                this.logToPlugin("iframeReady received. Propagating settings...", "Manager");
                this.propagateSettings();
                
                // Also send scan logs and status
                const frames = document.querySelectorAll('.tab-iframe, #settings-frame');
                frames.forEach(frame => {
                    if (frame && frame.contentWindow) {
                        frame.contentWindow.postMessage({ event: "updateScanLogs", payload: { logs: this.scanLogs } }, "*");
                        // Re-propagate status
                        frame.contentWindow.postMessage({ event: "updatePermissionsUI", payload: this.cachedPermissionsStatus || {} }, "*");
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

    logToPlugin(msg, source = "Manager") {
        // this.sendMessageToPlugin("logMessage", { message: `[${source}] ${msg}` });
    },

    toggle() {
        this.isOpen = !this.isOpen;
        const container = document.getElementById('settings-container');
        const gear = document.getElementById(this.gearId);
        
        if (this.isOpen) {
            if (container) container.classList.add('active');
            if (gear) gear.classList.add('settings-active');
            if (window.onSettingsOpened) window.onSettingsOpened();
            this.propagateSettings();
        } else {
            if (container) container.classList.remove('active');
            if (gear) gear.classList.remove('settings-active');
            if (window.onSettingsClosed) window.onSettingsClosed();
        }
    },

    switchTab(tabId) {
        this.activeTab = tabId;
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

        this.logToPlugin(`Received from Rust: ${ev}`, "Rust-Backend");

        if (ev === "didReceiveGlobalSettings") {
            this.globalSettings = pl.settings || {};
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

        if (ev === "updateSettings" && pl) {
            this.lastSettings = { ...this.lastSettings, ...pl };
        }

        if (ev === "sendLogsToUI" && pl) {
            this.cachedPluginLogs = pl;
        }

        if (ev === "updatePermissionsUI") {
            this.cachedPermissionsStatus = pl;
        }

        if (ev === "updateDependencyStatus") {
            this.cachedDependencyStatus = pl;
            this.scanLogs = pl.logs || [];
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

    updateUI(settings) {
        if (!settings) return;
        this.logToPlugin(`updateUI called. action_id=${settings.action_id}, key=${settings.key}`, "UI-Tab");
        this.lastSettings = { ...this.lastSettings, ...settings };
        this.propagateSettings();
    },

    propagateSettings() {
        const settings = this.lastSettings || {};
        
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
                    
                    // ARCHITECTURE NOTE: Elgato CEF Security Bypass
                    // The standard Chromium Embedded Framework (CEF) used by the Elgato/OpenDeck software 
                    // blocks or restricts standard 'contextmenu' events. To bypass this security restriction 
                    // and allow right-click interactions, we attach natively via 'mousedown' and filter for 
                    // 'e.button === 2'. This ensures our custom context menu works despite CEF limitations.
                    btn.onmousedown = (e) => {
                        this.logToPlugin(`Mousedown on ${type}. Button: ${e.button}`, "UI-Tab");
                        if (e.button !== 2) return; // Only process right-clicks
                        e.preventDefault();
                        e.stopPropagation();
                        if (!settings[type] || settings[type] === "") {
                            this.logToPlugin(`No image set for ${type}. Returning.`, "UI-Tab");
                            return;
                        }
                        
                        this.logToPlugin(`Opening context menu for ${type}.`, "UI-Tab");
                        let ctxMenu = document.getElementById('od-ctx-menu');
                        if (!ctxMenu) {
                            ctxMenu = document.createElement('div');
                            ctxMenu.id = 'od-ctx-menu';
                            document.body.appendChild(ctxMenu);
                            document.addEventListener('mousedown', (ev) => { 
                                if (ev.target.id !== 'ctx-clear-btn' && ev.target.id !== 'od-ctx-menu') {
                                    ctxMenu.style.display = 'none'; 
                                }
                            });
                        }
                        
                        ctxMenu.innerHTML = `<div class="ctx-item" id="ctx-clear-btn">❌ Clear Image</div>`;
                        ctxMenu.style.display = 'block';
                        ctxMenu.style.left = e.clientX + 'px';
                        ctxMenu.style.top = e.clientY + 'px';
                        
                        document.getElementById('ctx-clear-btn').onclick = () => {
                            const newSettings = { ...settings };
                            newSettings[type] = "";
                            
                            let state = 0;
                            if (type === 'img_pressed' || type === 'img_toggle') state = 1;
                            
                            if (window.websocket && this.pluginUUID) {
                                window.websocket.send(JSON.stringify({
                                    event: "setImage",
                                    context: this.pluginUUID,
                                    payload: { image: "", target: 0, state: state }
                                }));
                                window.websocket.send(JSON.stringify({
                                    event: "setSettings",
                                    context: this.pluginUUID,
                                    payload: newSettings
                                }));
                                if (typeof window.lastSettings !== 'undefined') window.lastSettings = newSettings;
                                this.lastSettings = newSettings;
                                this.propagateSettings();
                                window.websocket.send(JSON.stringify({ event: "sendToPlugin", context: this.pluginUUID, payload: { event: "syncDial" } }));
                            }
                            ctxMenu.style.display = 'none';
                        };
                    };
                    // Also disable the default context menu just in case it is allowed
                    btn.oncontextmenu = (e) => e.preventDefault();
                }
            }
        });

        const frames = document.querySelectorAll('.tab-iframe, #settings-frame');
        frames.forEach(frame => {
            if (frame && frame.contentWindow) {
                this.logToPlugin(`Propagating settings to iframe: ${frame.id} | iframe src: ${frame.src}`, "Manager");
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
        if (window.websocket) {
            // Keep track of all global settings locally to prevent overwriting during partial updates
            if (!this.globalSettings) this.globalSettings = {};
            this.globalSettings[key] = value;

            window.websocket.send(JSON.stringify({
                event: "setGlobalSettings",
                context: this.pluginUUID,
                payload: this.globalSettings
            }));
        }
    },

    triggerIconPick(type) {
        let input = document.getElementById('global-icon-picker');
        if (!input) {
            input = document.createElement('input');
            input.type = 'file';
            input.id = 'global-icon-picker';
            input.accept = 'image/png, image/jpeg, image/gif, image/webp';
            input.style.display = 'none';
            document.body.appendChild(input);
        }
        
        input.onchange = (e) => {
            const file = e.target.files[0];
            if (!file) return;
            
            const reader = new FileReader();
            reader.onload = (ev) => {
                const img = new Image();
                img.onload = () => {
                    const canvas = document.createElement('canvas');
                    canvas.width = 144; canvas.height = 144;
                    const ctx = canvas.getContext('2d');
                    ctx.drawImage(img, 0, 0, 144, 144);
                    const base64 = canvas.toDataURL('image/png');
                    
                    if (window.websocket && this.pluginUUID) {
                        this.logToPlugin("Custom image parsed and sent to backend", "UI-Tab");
                        let state = 0;
                        if (type === 'img_pressed' || type === 'img_toggle') state = 1;

                        // Send native setImage command to OpenDeck so it saves the image physically to the layout profile
                        window.websocket.send(JSON.stringify({
                            event: "setImage",
                            context: this.pluginUUID,
                            payload: {
                                image: base64,
                                target: 0,
                                state: state
                            }
                        }));

                        // Also save it to our settings so our backend can access it if needed
                        const newSettings = { ...(this.lastSettings || {}) };
                        newSettings[type] = base64;
                        window.websocket.send(JSON.stringify({
                            event: "setSettings",
                            context: this.pluginUUID,
                            payload: newSettings
                        }));

                        // If there is a global lastSettings in the HTML file, try to sync it to prevent it overwriting us later
                        if (typeof window.lastSettings !== 'undefined') window.lastSettings = newSettings;

                        this.lastSettings = newSettings;
                        this.propagateSettings();

                        window.websocket.send(JSON.stringify({ event: "sendToPlugin", context: this.pluginUUID, payload: { event: "syncDial" } }));
                    }
                };
                img.src = ev.target.result;
            };
            reader.readAsDataURL(file);
        };
        input.click();
    }
};

window.triggerIconPick = (type) => SettingsManager.triggerIconPick(type);
