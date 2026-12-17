/**
 * mini-log.js — Shared Tab-Scoped Live Debug Log Renderer
 *
 * FOR HUMANS (NO CODING REQUIRED):
 * Gives the Permissions, Dependencies, and Global settings tabs the exact same
 * live, color-coded Debug Log look as the main Debug Log tab (purple [UI] vs.
 * cyan [BACK] badges, timestamps, amber/red warnings), EXCEPT each tab only
 * shows logs relevant to THAT tab so you can immediately verify your changes
 * took effect without noise from button presses.
 * The main Debug Log tab remains the master viewer that shows EVERYTHING.
 *
 * FOR FUTURE AIs:
 * - Reads real structured lines from `sendLogsToUI` (`plugin.log` tail) instead
 *   of faking client-side timestamps or appending duplicate rows.
 * - Auto-polls `requestLogs` every 1.5s ONLY while `settingsVisibilityChanged`
 *   reports `open === true && activeTab === config.tabName`, pausing cleanly
 *   when leaving the tab or closing Settings.
 * - Never calls `logMessage` inside the render/poll loop to avoid feedback loops.
 */
window.ScopedMiniLog = (function () {
    function escapeHtml(str) {
        return String(str)
            .replace(/&/g, "&amp;")
            .replace(/</g, "&lt;")
            .replace(/>/g, "&gt;")
            .replace(/"/g, "&quot;");
    }

    function getCategoryClass(cat, level) {
        if (level === "ERROR") return "tag-error";
        if (level === "WARN") return "tag-warn";
        if (cat === "KEY" || cat === "DIAL" || cat === "MACRO") return "tag-key";
        if (cat === "SIM") return "tag-sim";
        if (cat === "ICON") return "tag-icon";
        if (cat === "SETTINGS" || cat === "NAV" || cat === "CONFIG") return "tag-settings";
        return "tag-cat";
    }

    function parseLine(line) {
        let rest = line;
        const tags = [];
        for (let i = 0; i < 4; i++) {
            const m = rest.match(/^\[([^\]]+)\]\s*/);
            if (!m) break;
            tags.push(m[1]);
            rest = rest.slice(m[0].length);
        }
        const timeStr = tags[0] || "";
        const shortTime = timeStr.includes(" ") ? timeStr.split(" ")[1] : timeStr;
        let levelStr = "INFO";
        let sourceStr = "";
        let catStr = "";

        for (let i = 1; i < tags.length; i++) {
            const t = tags[i];
            if (t === "INFO" || t === "WARN" || t === "ERROR" || t === "DEBUG") {
                levelStr = t;
            } else if (t === "UI" || t === "BACKEND") {
                sourceStr = t;
            } else if (!catStr) {
                catStr = t;
            }
        }
        return { timeStr, shortTime, levelStr, sourceStr, catStr, message: rest };
    }

    function copyTextReliable(text) {
        if (navigator.clipboard && navigator.clipboard.writeText) {
            return navigator.clipboard.writeText(text).catch(() => fallbackCopy(text));
        }
        return Promise.resolve(fallbackCopy(text));
    }

    function fallbackCopy(text) {
        const ta = document.createElement('textarea');
        ta.value = text;
        ta.style.position = 'fixed';
        ta.style.opacity = '0';
        document.body.appendChild(ta);
        ta.focus();
        ta.select();
        try { document.execCommand('copy'); } catch (_) {}
        document.body.removeChild(ta);
    }

    function init(config) {
        const container = document.getElementById(config.containerId);
        if (!container) return null;

        const tabName = config.tabName;
        const title = config.title || `${tabName} Log`;
        const matchLine = config.matchLine || (() => true);
        const emptyText = config.emptyText || `Waiting for ${tabName.toLowerCase()} events...`;
        const maxDisplayLines = config.maxLines || 80;

        container.className = "scoped-log-shell";
        container.innerHTML = `
            <div class="scoped-log-header">
                <div class="scoped-log-title-wrap">
                    <span class="scoped-live-pill live-active" id="${config.containerId}-live">
                        <span class="scoped-live-dot"></span>LIVE
                    </span>
                    <span>${escapeHtml(title)}</span>
                </div>
                <div class="scoped-log-meta">
                    <span><b style="color:#e09eff;">UI</b> / <b style="color:var(--od-blue);">BACK</b></span>
                    <button class="scoped-mini-btn" id="${config.containerId}-copy" title="Copy ${escapeHtml(title)}">${window.HUDIcons ? window.HUDIcons.svg('copy', 12) : 'Copy'}</button>
                </div>
            </div>
            <div class="scoped-log-viewer" id="${config.containerId}-viewer">
                <div style="text-align:center; padding:6px; opacity:0.55;">${escapeHtml(emptyText)}</div>
            </div>
        `;

        const viewer = document.getElementById(`${config.containerId}-viewer`);
        const livePill = document.getElementById(`${config.containerId}-live`);
        const copyBtn = document.getElementById(`${config.containerId}-copy`);

        let lastRaw = null;
        let lastMatched = [];
        let initialRenderDone = false;
        let isTabVisible = true;
        let pollTimer = null;

        function requestNow() {
            window.parent.postMessage({ event: "requestLogs" }, "*");
        }

        function syncLoop() {
            if (livePill) livePill.classList.toggle("live-active", isTabVisible);
            if (pollTimer) {
                clearInterval(pollTimer);
                pollTimer = null;
            }
            if (isTabVisible) {
                requestNow();
                pollTimer = setInterval(() => {
                    if (isTabVisible && !document.hidden) {
                        requestNow();
                    }
                }, 1500);
            }
        }

        function render(rawLogs) {
            if (rawLogs === lastRaw) return;
            lastRaw = rawLogs;

            const wasNearBottom = !initialRenderDone ||
                (viewer.scrollHeight - viewer.scrollTop - viewer.clientHeight < 36);

            const allLines = (rawLogs || "").split("\n");
            const matched = [];
            for (const line of allLines) {
                if (!line.trim()) continue;
                const parsed = parseLine(line);
                if (matchLine(line, parsed)) {
                    matched.push({ line, parsed });
                }
            }

            const slice = matched.slice(-maxDisplayLines);
            lastMatched = slice.map(m => m.line);

            if (slice.length === 0) {
                viewer.innerHTML = `<div style="text-align:center; padding:6px; opacity:0.55;">${escapeHtml(emptyText)}</div>`;
                return;
            }

            let html = "";
            for (const { parsed } of slice) {
                const srcBadge = parsed.sourceStr === "UI"
                    ? `<span class="log-tag tag-src-ui">UI</span>`
                    : parsed.sourceStr === "BACKEND"
                        ? `<span class="log-tag tag-src-back">BACK</span>`
                        : "";
                const catLabel = parsed.catStr || parsed.levelStr;
                const catClass = getCategoryClass(parsed.catStr, parsed.levelStr);
                const msgClass = parsed.levelStr === "ERROR"
                    ? "log-msg log-msg-error"
                    : parsed.levelStr === "WARN"
                        ? "log-msg log-msg-warn"
                        : "log-msg";

                html += `
                    <div class="log-line">
                        <span class="log-time" title="${escapeHtml(parsed.timeStr)}">${escapeHtml(parsed.shortTime)}</span>
                        ${srcBadge}
                        <span class="log-tag ${catClass}">${escapeHtml(catLabel)}</span>
                        <span class="${msgClass}">${escapeHtml(parsed.message)}</span>
                    </div>`;
            }

            viewer.innerHTML = html;
            if (wasNearBottom) {
                viewer.scrollTop = viewer.scrollHeight;
            }
            initialRenderDone = true;
        }

        if (copyBtn) {
            copyBtn.onclick = () => {
                const header = `--- Linux Citizen ${title} (${lastMatched.length} lines) ---`;
                const text = lastMatched.length > 0
                    ? `${header}\n${lastMatched.join("\n")}`
                    : `${header}\n(no entries yet)`;
                copyTextReliable(text).then(() => {
                    copyBtn.innerHTML = window.HUDIcons ? window.HUDIcons.svg('check', 12, 'hud-ok') : 'OK';
                    setTimeout(() => copyBtn.innerHTML = window.HUDIcons ? window.HUDIcons.svg('copy', 12) : 'Copy', 1400);
                });
            };
        }

        window.addEventListener("message", (event) => {
            const data = event.data;
            if (!data) return;

            if (data.event === "settingsVisibilityChanged" && data.payload) {
                isTabVisible = !!data.payload.open && (!data.payload.activeTab || data.payload.activeTab === tabName);
                syncLoop();
                return;
            }

            if (data.event === "sendLogsToUI" && data.payload) {
                render(data.payload.logs || "");
            }
        });

        syncLoop();

        return {
            triggerRefresh(delayMs = 200) {
                setTimeout(requestNow, delayMs);
            }
        };
    }

    return { init };
})();
