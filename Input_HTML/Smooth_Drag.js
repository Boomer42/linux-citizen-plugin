/**
 * Smooth_Drag.js — 60fps Pointer + FLIP Slide-Out-of-the-Way Drag-and-Drop Engine
 *
 * FOR HUMANS (NO CODING REQUIRED):
 * Replaces clunky default browser dragging across Linux Citizen with smooth, spring-animated
 * tile movement:
 *   - Pick up a Deck Map key, Macro step, or Statistics card and it lifts smoothly under your cursor.
 *   - Neighboring tiles physically glide out of the way in real time so you can see exactly where
 *     your tile will land before you let go!
 *   - Release to watch the tile glide cleanly into its new socket.
 *
 * FOR FUTURE AIs:
 * - Injects its own minimal `.sd-*` styles once into `<head>` so every action HTML page gets
 *   identical floating-ghost elevation, drop-socket styling, and FLIP motion automatically.
 * - Uses Pointer Events (`pointerdown`/`pointermove`/`pointerup`) with a 5px drag threshold so
 *   normal clicks, `<input>`, `<select>`, and `<button>` controls inside items remain 100% crisp.
 * - Exposes two reusable modes on `window.SmoothDrag`:
 *     1. `enableSwapGrid(container, opts)` — 1-to-1 grid swap (Deck Map) where the hovered target
 *        tile slides into the vacated source slot while dragging.
 *     2. `enableReorder(container, opts)`  — FLIP live-reorder (Custom Group steps & Statistics
 *        grid) where every displaced sibling glides smoothly to its new slot as you drag.
 */
(function (global) {
    const EASE = "cubic-bezier(0.22, 1, 0.36, 1)";
    const DRAG_THRESHOLD = 5;

    function injectStylesOnce() {
        if (document.getElementById("smooth-drag-styles")) return;
        const style = document.createElement("style");
        style.id = "smooth-drag-styles";
        style.textContent = `
            .sd-ghost {
                position: fixed !important;
                margin: 0 !important;
                z-index: 9995 !important;
                pointer-events: none !important;
                box-sizing: border-box !important;
                will-change: transform;
                box-shadow: 0 14px 30px rgba(0, 0, 0, 0.72), 0 0 0 1.5px rgba(56, 189, 248, 0.85) !important;
                background: #132234 !important;
                border-color: #38bdf8 !important;
                opacity: 0.96 !important;
            }
            .sd-placeholder {
                opacity: 0.22 !important;
                border-style: dashed !important;
                border-color: rgba(56, 189, 248, 0.65) !important;
                background: rgba(56, 189, 248, 0.08) !important;
                box-shadow: inset 0 0 0 1px rgba(56, 189, 248, 0.32) !important;
                transform: scale(0.96);
                transition: opacity 0.16s ease, transform 0.18s ${EASE} !important;
            }
            .sd-swap-socket {
                position: fixed !important;
                z-index: 9990 !important;
                pointer-events: none !important;
                box-sizing: border-box !important;
                border-radius: 7px;
                border: 1.5px dashed rgba(52, 211, 153, 0.85);
                background: rgba(52, 211, 153, 0.12);
                box-shadow: inset 0 0 12px rgba(52, 211, 153, 0.2);
                transition: left 180ms ${EASE}, top 180ms ${EASE}, width 180ms ${EASE}, height 180ms ${EASE}, opacity 140ms ease;
            }
            .sd-displaced {
                z-index: 5 !important;
                border-color: rgba(56, 189, 248, 0.55) !important;
                box-shadow: 0 8px 18px rgba(0, 0, 0, 0.45) !important;
            }
            body.sd-dragging-active, body.sd-dragging-active * {
                cursor: grabbing !important;
                user-select: none !important;
                -webkit-user-select: none !important;
            }
        `;
        document.head.appendChild(style);
    }

    function isInteractiveTarget(target, handleSelector) {
        if (!target) return false;
        if (handleSelector && target.closest(handleSelector)) return false;
        return !!target.closest("input, select, textarea, button[data-no-drag], a, .del-btn, .mode-pill-btn, .step-btn");
    }

    function makeFloatingGhost(srcEl, rect) {
        const ghost = srcEl.cloneNode(true);
        ghost.removeAttribute("id");
        ghost.classList.remove("sd-placeholder", "sd-displaced", "drag-over", "drag-source", "dragging");
        ghost.classList.add("sd-ghost");
        ghost.style.left = rect.left + "px";
        ghost.style.top = rect.top + "px";
        ghost.style.width = rect.width + "px";
        ghost.style.height = rect.height + "px";
        ghost.style.transform = "translate3d(0, 0, 0) scale(1.05)";
        ghost.style.transition = `transform 120ms ${EASE}, box-shadow 120ms ease`;
        document.body.appendChild(ghost);
        return ghost;
    }

    /**
     * Mode 1: Grid Swap with real-time "Slide Out of the Way" animation (Deck Map).
     * When hovering over a valid destination tile, that tile smoothly translates into the
     * source tile's vacated slot while a glowing landing socket highlights under the cursor!
     */
    function enableSwapGrid(container, opts) {
        if (!container) return;
        injectStylesOnce();

        // Prevent duplicate listener attachment across re-renders
        if (container._sdSwapCleanup) container._sdSwapCleanup();

        const itemSelector = opts.itemSelector || ".dm-tile";
        const canDrag = opts.canDrag || (() => true);
        const canDrop = opts.canDrop || ((dst, src) => dst !== src);
        const onSwap = opts.onSwap || (() => {});

        let state = null;
        let suppressClickUntil = 0;

        const onClickCapture = (e) => {
            if (Date.now() < suppressClickUntil) {
                e.preventDefault();
                e.stopPropagation();
            }
        };

        const cleanupDrag = () => {
            if (!state) return;
            document.body.classList.remove("sd-dragging-active");
            if (state.ghost) state.ghost.remove();
            if (state.socket) state.socket.remove();
            if (state.srcEl) {
                state.srcEl.classList.remove("sd-placeholder");
                state.srcEl.style.transition = "";
                state.srcEl.style.transform = "";
            }
            if (state.hoveredEl) {
                state.hoveredEl.classList.remove("sd-displaced");
                state.hoveredEl.style.transition = "";
                state.hoveredEl.style.transform = "";
            }
            state.allItems.forEach((el) => {
                el.style.transition = "";
                el.style.transform = "";
                el.classList.remove("sd-displaced");
            });
            window.removeEventListener("pointermove", onPointerMove);
            window.removeEventListener("pointerup", onPointerUp);
            window.removeEventListener("pointercancel", onPointerCancel);
            state = null;
        };

        const setHoveredTarget = (nextEl) => {
            if (!state || state.hoveredEl === nextEl) return;

            // Slide previously displaced tile smoothly back to its home spot
            if (state.hoveredEl) {
                const prev = state.hoveredEl;
                prev.classList.remove("sd-displaced");
                prev.style.transition = `transform 220ms ${EASE}`;
                prev.style.transform = "translate3d(0, 0, 0)";
            }

            state.hoveredEl = nextEl;

            if (nextEl) {
                const srcRect = state.rects.get(state.srcEl);
                const dstRect = state.rects.get(nextEl);
                if (srcRect && dstRect) {
                    const shiftX = srcRect.left - dstRect.left;
                    const shiftY = srcRect.top - dstRect.top;
                    nextEl.classList.add("sd-displaced");
                    nextEl.style.transition = `transform 220ms ${EASE}`;
                    nextEl.style.transform = `translate3d(${shiftX}px, ${shiftY}px, 0)`;

                    if (state.socket) {
                        state.socket.style.left = dstRect.left + "px";
                        state.socket.style.top = dstRect.top + "px";
                        state.socket.style.width = dstRect.width + "px";
                        state.socket.style.height = dstRect.height + "px";
                        state.socket.style.opacity = "1";
                    }
                }
            } else if (state.socket) {
                state.socket.style.opacity = "0";
            }
        };

        const onPointerMove = (e) => {
            if (!state) return;
            const dx = e.clientX - state.startX;
            const dy = e.clientY - state.startY;

            if (!state.started) {
                if (Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
                state.started = true;
                suppressClickUntil = Date.now() + 400;
                document.body.classList.add("sd-dragging-active");

                const allItems = [...container.querySelectorAll(itemSelector)];
                const rects = new Map();
                allItems.forEach((el) => rects.set(el, el.getBoundingClientRect()));
                state.allItems = allItems;
                state.rects = rects;

                const srcRect = rects.get(state.srcEl);
                state.ghost = makeFloatingGhost(state.srcEl, srcRect);
                // Remove initial scale transition after lift so cursor tracking is 0ms lag
                requestAnimationFrame(() => {
                    if (state && state.ghost) state.ghost.style.transition = "box-shadow 120ms ease";
                });

                const socket = document.createElement("div");
                socket.className = "sd-swap-socket";
                socket.style.left = srcRect.left + "px";
                socket.style.top = srcRect.top + "px";
                socket.style.width = srcRect.width + "px";
                socket.style.height = srcRect.height + "px";
                socket.style.opacity = "0";
                document.body.appendChild(socket);
                state.socket = socket;

                state.srcEl.classList.add("sd-placeholder");
            }

            if (state.ghost) {
                state.ghost.style.transform = `translate3d(${dx}px, ${dy}px, 0) scale(1.06)`;
            }

            // Hit-test against original home rects so displaced tiles never cause flicker/oscillation!
            let hit = null;
            for (const el of state.allItems) {
                if (el === state.srcEl) continue;
                if (!canDrop(el, state.srcEl)) continue;
                const r = state.rects.get(el);
                if (!r) continue;
                if (e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom) {
                    hit = el;
                    break;
                }
            }
            setHoveredTarget(hit);
        };

        const finishDrop = (cancelled) => {
            if (!state) return;
            if (!state.started) {
                cleanupDrag();
                return;
            }
            suppressClickUntil = Date.now() + 350;
            const cur = state;
            const target = cancelled ? null : cur.hoveredEl;
            const srcRect = cur.rects.get(cur.srcEl);
            const landRect = (target && cur.rects.get(target)) ? cur.rects.get(target) : srcRect;

            window.removeEventListener("pointermove", onPointerMove);
            window.removeEventListener("pointerup", onPointerUp);
            window.removeEventListener("pointercancel", onPointerCancel);

            if (cur.socket) cur.socket.style.opacity = "0";
            if (!target && cur.hoveredEl) setHoveredTarget(null);

            if (cur.ghost && srcRect && landRect) {
                const landDx = landRect.left - srcRect.left;
                const landDy = landRect.top - srcRect.top;
                cur.ghost.style.transition = `transform 185ms ${EASE}, box-shadow 185ms ease`;
                cur.ghost.style.transform = `translate3d(${landDx}px, ${landDy}px, 0) scale(1)`;
                cur.ghost.style.boxShadow = "0 4px 12px rgba(0, 0, 0, 0.45)";
            }

            const srcEl = cur.srcEl;
            setTimeout(() => {
                cleanupDrag();
                if (target && srcEl && target !== srcEl) {
                    onSwap(srcEl, target);
                }
            }, 190);
        };

        const onPointerUp = () => finishDrop(false);
        const onPointerCancel = () => finishDrop(true);

        const onPointerDown = (e) => {
            if (e.button !== 0 || state) return;
            const item = e.target.closest(itemSelector);
            if (!item || !container.contains(item)) return;
            if (!canDrag(item)) return;

            state = {
                srcEl: item,
                startX: e.clientX,
                startY: e.clientY,
                started: false,
                ghost: null,
                socket: null,
                hoveredEl: null,
                allItems: [],
                rects: new Map()
            };
            window.addEventListener("pointermove", onPointerMove);
            window.addEventListener("pointerup", onPointerUp);
            window.addEventListener("pointercancel", onPointerCancel);
        };

        container.addEventListener("pointerdown", onPointerDown);
        container.addEventListener("click", onClickCapture, true);

        container._sdSwapCleanup = () => {
            cleanupDrag();
            container.removeEventListener("pointerdown", onPointerDown);
            container.removeEventListener("click", onClickCapture, true);
        };
    }

    /**
     * Mode 2: FLIP Live Reorder (Custom Group Bind macro steps & Live Statistics card grid).
     * As you drag a card/step across siblings, every displaced tile physically slides out of the
     * way using 60fps FLIP (`First -> Last -> Invert -> Play`) CSS transforms!
     */
    function enableReorder(container, opts) {
        if (!container) return;
        injectStylesOnce();

        if (container._sdReorderCleanup) container._sdReorderCleanup();

        const itemSelector = opts.itemSelector;
        const handleSelector = opts.handleSelector || null;
        const canDrag = opts.canDrag || (() => true);
        const onCommit = opts.onCommit || (() => {});

        let state = null;
        let suppressClickUntil = 0;

        const onClickCapture = (e) => {
            if (Date.now() < suppressClickUntil) {
                e.preventDefault();
                e.stopPropagation();
            }
        };

        const cleanup = () => {
            if (!state) return;
            document.body.classList.remove("sd-dragging-active");
            if (state.ghost) state.ghost.remove();
            if (state.srcEl) {
                state.srcEl.classList.remove("sd-placeholder", "dragging");
            }
            window.removeEventListener("pointermove", onPointerMove);
            window.removeEventListener("pointerup", onPointerUp);
            window.removeEventListener("pointercancel", onPointerCancel);
            state = null;
        };

        const flipMovePlaceholder = (srcEl, moveFn) => {
            const siblings = [...container.querySelectorAll(itemSelector)].filter((el) => el !== srcEl);
            const firstRects = new Map();
            siblings.forEach((el) => firstRects.set(el, el.getBoundingClientRect()));

            moveFn();

            siblings.forEach((el) => {
                const first = firstRects.get(el);
                const last = el.getBoundingClientRect();
                if (!first) return;
                const dx = first.left - last.left;
                const dy = first.top - last.top;
                if (Math.abs(dx) < 0.5 && Math.abs(dy) < 0.5) return;

                el.style.transition = "none";
                el.style.transform = `translate3d(${dx}px, ${dy}px, 0)`;
                // Force synchronous layout so the inverted frame commits before playing forward
                void el.offsetHeight;
                el.style.transition = `transform 220ms ${EASE}`;
                el.style.transform = "translate3d(0, 0, 0)";
            });
        };

        const onPointerMove = (e) => {
            if (!state) return;
            const dx = e.clientX - state.startX;
            const dy = e.clientY - state.startY;

            if (!state.started) {
                if (Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
                state.started = true;
                suppressClickUntil = Date.now() + 400;
                document.body.classList.add("sd-dragging-active");

                const srcRect = state.srcEl.getBoundingClientRect();
                state.origRect = srcRect;
                state.ghost = makeFloatingGhost(state.srcEl, srcRect);
                requestAnimationFrame(() => {
                    if (state && state.ghost) state.ghost.style.transition = "box-shadow 120ms ease";
                });
                state.srcEl.classList.add("sd-placeholder", "dragging");
            }

            if (state.ghost) {
                state.ghost.style.transform = `translate3d(${dx}px, ${dy}px, 0) scale(1.03)`;
            }

            // Throttle re-sorts slightly so tiles finish gliding smoothly without jitter
            const now = performance.now();
            if (now - state.lastSortAt < 85) return;

            const all = [...container.querySelectorAll(itemSelector)];
            let target = null;
            for (const el of all) {
                if (el === state.srcEl) continue;
                const r = el.getBoundingClientRect();
                if (e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom) {
                    target = el;
                    break;
                }
            }
            if (!target) return;

            const srcIdx = all.indexOf(state.srcEl);
            const tgtIdx = all.indexOf(target);
            if (srcIdx === -1 || tgtIdx === -1 || srcIdx === tgtIdx) return;

            state.lastSortAt = now;
            state.moved = true;
            flipMovePlaceholder(state.srcEl, () => {
                if (srcIdx < tgtIdx) {
                    container.insertBefore(state.srcEl, target.nextSibling);
                } else {
                    container.insertBefore(state.srcEl, target);
                }
            });
        };

        const finishDrop = () => {
            if (!state) return;
            if (!state.started) {
                cleanup();
                return;
            }
            suppressClickUntil = Date.now() + 350;
            const cur = state;
            const moved = cur.moved;
            const landRect = cur.srcEl.getBoundingClientRect();

            window.removeEventListener("pointermove", onPointerMove);
            window.removeEventListener("pointerup", onPointerUp);
            window.removeEventListener("pointercancel", onPointerCancel);

            if (cur.ghost && cur.origRect) {
                const landDx = landRect.left - cur.origRect.left;
                const landDy = landRect.top - cur.origRect.top;
                cur.ghost.style.transition = `transform 180ms ${EASE}, box-shadow 180ms ease`;
                cur.ghost.style.transform = `translate3d(${landDx}px, ${landDy}px, 0) scale(1)`;
                cur.ghost.style.boxShadow = "0 4px 12px rgba(0, 0, 0, 0.4)";
            }

            setTimeout(() => {
                // Clear leftover inline transforms on siblings cleanly
                container.querySelectorAll(itemSelector).forEach((el) => {
                    el.style.transition = "";
                    el.style.transform = "";
                });
                cleanup();
                if (moved) onCommit();
            }, 185);
        };

        const onPointerDown = (e) => {
            if (e.button !== 0 || state) return;
            const item = e.target.closest(itemSelector);
            if (!item || !container.contains(item)) return;
            if (!canDrag(item, e)) return;
            if (isInteractiveTarget(e.target, handleSelector)) return;

            state = {
                srcEl: item,
                startX: e.clientX,
                startY: e.clientY,
                started: false,
                moved: false,
                lastSortAt: 0,
                origRect: null,
                ghost: null
            };
            window.addEventListener("pointermove", onPointerMove);
            window.addEventListener("pointerup", onPointerUp);
            window.addEventListener("pointercancel", onPointerCancel);
        };

        const onPointerUp = () => finishDrop();
        const onPointerCancel = () => finishDrop();

        container.addEventListener("pointerdown", onPointerDown);
        container.addEventListener("click", onClickCapture, true);

        container._sdReorderCleanup = () => {
            cleanup();
            container.removeEventListener("pointerdown", onPointerDown);
            container.removeEventListener("click", onClickCapture, true);
        };
    }

    global.SmoothDrag = { enableSwapGrid, enableReorder };
})(window);
