// Puts rows that are far off screen to sleep, so WebKit can drop their pictures. It keeps
// every row it ever drew otherwise, and at 4K a home screen with many add-ons fills the memory.
// Rows within three quarters of a screen stay awake: the remote only ever moves to the next one.
(() => {
    const ROWS = '[class*="meta-row-container"]';
    const seen = new WeakSet();

    const style = document.createElement('style');
    style.textContent = '[data-tv-asleep] { content-visibility: hidden !important; }';

    const update = (entries) => {
        for (const { target, isIntersecting, boundingClientRect: box } of entries) {
            if (isIntersecting) {
                target.removeAttribute('data-tv-asleep');
                target.style.containIntrinsicSize = '';
            } else if (box.height > 0 && !target.contains(document.activeElement)) {
                // Same size asleep as awake, so nothing on the page moves.
                const css = getComputedStyle(target);
                const inside = (size, ...edges) =>
                    `${size - edges.reduce((sum, edge) => sum + parseFloat(css[edge]), 0)}px`;
                target.style.containIntrinsicSize = [
                    inside(box.width, 'paddingLeft', 'paddingRight', 'borderLeftWidth', 'borderRightWidth'),
                    inside(box.height, 'paddingTop', 'paddingBottom', 'borderTopWidth', 'borderBottomWidth'),
                ].join(' ');
                target.setAttribute('data-tv-asleep', '');
            }
        }
    };

    // The margin only counts from the element that scrolls, so each one gets its own observer.
    const observers = new WeakMap();
    const observe = (row) => {
        let scroller = row.parentElement;
        while (scroller && !/auto|scroll/.test(getComputedStyle(scroller).overflowY)) scroller = scroller.parentElement;
        if (!scroller) return;
        if (!observers.has(scroller)) {
            observers.set(scroller, new IntersectionObserver(update, { root: scroller, rootMargin: '75% 0px' }));
        }
        observers.get(scroller).observe(row);
    };

    const start = () => {
        document.head.append(style);
        const find = () => {
            for (const row of document.querySelectorAll(ROWS)) {
                if (!seen.has(row)) {
                    seen.add(row);
                    observe(row);
                }
            }
        };
        let waiting = false;
        new MutationObserver(() => {
            if (waiting) return;
            waiting = true;
            setTimeout(() => { waiting = false; find(); }, 200);
        }).observe(document.body, { childList: true, subtree: true });
        find();
    };

    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start);
    else start();
})();
