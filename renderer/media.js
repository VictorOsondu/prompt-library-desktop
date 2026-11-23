(function exposeMedia(root) {
    // Bound native work and discard queued work whose view has gone away.
    function createQueue({ concurrency = 2, capacity = 512 } = {}) {
        let active = 0;
        const waiting = [];
        function pump() {
            while (active < concurrency && waiting.length) {
                const job = waiting.shift();
                if (!job.current()) { job.resolve(undefined); continue; }
                active++;
                Promise.resolve().then(() => job.current() ? job.work() : undefined)
                    .then(value => job.resolve(job.current() ? value : undefined), job.reject)
                    .finally(() => { active--; pump(); });
            }
        }
        return {
            run(work, current = () => true) {
                // Remove obsolete jobs immediately rather than let them crowd out a new view.
                for (let i = waiting.length - 1; i >= 0; i--) {
                    if (!waiting[i].current()) waiting.splice(i, 1)[0].resolve(undefined);
                }
                if (waiting.length >= capacity) return Promise.reject(new Error('Image previews are busy. Reopen this prompt to try again.'));
                return new Promise((resolve, reject) => { waiting.push({ work, current, resolve, reject }); pump(); });
            },
        };
    }
    const api = { createQueue };
    if (typeof module !== 'undefined' && module.exports) module.exports = api;
    if (root) root.PromptLibraryMedia = api;
})(typeof window !== 'undefined' ? window : globalThis);
