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

    async init(containerId, gearId, uuid) {
        this.containerId = containerId;
        this.gearId = gearId;
        this.pluginUUID = uuid;

        const gear = document.getElementById(gearId);
        if (gear) gear.onclick = () => this.toggle();

        try {
            const container = document.getElementById(containerId);
            const resp = await fetch('settings_template.html?v=1.0');
            if (resp.ok) {
                container.innerHTML = await resp.text();
                this.switchTab('Local');
            }
        } catch (e) { console.error("Settings Init Error:", e); }

        window.addEventListener('keydown', (e) => {
            if (e.key === 'Escape' && this.isOpen) this.toggle();
        });

        window.addEventListener('message', (event) => {
            if (!event.data) return;
            const data = event.data;
            if (data.event === "requestInverseResolvedBinds") this.sendMessageToPlugin("requestInverseResolvedBinds");
            if (data.type === "globalSettingChanged") this.saveGlobal(data.key, data.value);
            if (data.event === "openFilePicker") this.sendMessageToPlugin("openFilePicker");
            if (data.event === "requestLogs") this.sendMessageToPlugin("requestLogs");
            if (data.event === "requestPermissionsStatus") this.sendMessageToPlugin("requestPermissionsStatus");
            if (data.event === "requestDependencyStatus") this.sendMessageToPlugin("requestDependencyStatus");
            
            if (data.event === "iframeReady") {
                this.propagateSettings();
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

        const frame = document.getElementById('settings-frame');
        if (frame) {
            frame.src = `tabs/${tabId}.html?v=1.0`;
        }
    },

    handlePluginMessage(data) {
        if (!data || !data.payload) return;
        const ev = data.payload.event;
        const pl = data.payload.payload;
        const frame = document.getElementById('settings-frame');
        if (frame && frame.contentWindow) frame.contentWindow.postMessage({ event: ev, payload: pl }, "*");
    },

    updateUI(settings) {
        if (!settings) return;
        // Merge new settings bits into the cache
        this.lastSettings = { ...this.lastSettings, ...settings };
        this.propagateSettings();
    },

    propagateSettings() {
        const frame = document.getElementById('settings-frame');
        if (frame && frame.contentWindow && Object.keys(this.lastSettings).length > 0) {
            frame.contentWindow.postMessage({ event: "updateSettings", payload: this.lastSettings }, "*");
        }
    },

    saveGlobal(key, value) {
        if (window.websocket) {
            window.websocket.send(JSON.stringify({
                event: "setGlobalSettings",
                context: this.pluginUUID,
                payload: { [key]: value }
            }));
        }
    }
};
