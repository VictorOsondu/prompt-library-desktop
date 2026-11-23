import os from 'node:os';
import { captureSource } from './readiness-snapshot.mjs';
const candidate = captureSource(process.cwd());
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
const requireBrowser = createRequire(resolve('tools/browser/package.json'));
const { chromium } = requireBrowser('./node_modules/playwright');
const browser = await chromium.launch(process.env.PLAYWRIGHT_EXECUTABLE_PATH ? { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH } : {});
try {
    const page = await browser.newPage({ viewport: { width: 1100, height: 750 } });
    page.setDefaultTimeout(15000);
    await page.addInitScript(() => {
        window.__TAURI__ = { core: { invoke: async command => {
            if (command === 'get_library_status') return { ready: true };
            if (command === 'get_folders') return [{ id: 'default', name: 'My Prompts', color: '', prompts: [] }];
            if (command === 'get_settings') return { theme: 'dark' };
            if (command === 'get_runtime_status') return { library_ready: true, shortcut_state: 'active', active_shortcut: 'Ctrl+Shift+S' };
            throw new Error(`Unexpected command: ${command}`);
        } } };
    });
    const watchdog=setTimeout(()=>{process.stderr.write('Renderer measurement timed out\n');process.exit(1);},90000);
    watchdog.unref();
    const errors=[];
    page.on('pageerror', error=>errors.push(error.message));
    await page.goto(pathToFileURL(resolve('renderer/index.html')).href);
    await page.locator('body.app-ready').waitFor();
    const cases=[];
    for (const spec of [{ name: 'typical_text', folders: 20, prompts: 1000, bytes: 5000 }, { name: 'maximum_prompts_one_folder', folders: 1, prompts: 20000, bytes: 200 }, { name: 'maximum_folders', folders: 2000, prompts: 2000, bytes: 200 }]) {
        const result=await page.evaluate(async spec=>{
            folders=Array.from({length:spec.folders},(_,index)=>({id:`f-${index}`,name:`Folder ${index}`,color:'',prompts:[]}));
            for(let index=0;index<spec.prompts;index++) folders[index%spec.folders].prompts.push({id:`p-${index}`,name:`Prompt ${index}`,text:`Unique topic ${index}. `+'Reusable text. '.repeat(Math.ceil(spec.bytes/15)),tags:['work',`tag-${index%20}`],images:[],favorite:false,created_at:'2026-11-09T12:00:00Z',updated_at:'2026-11-09T12:00:00Z'});
            activeFolderId=folders[0].id;
            searchInput.value='';
            const begin=performance.now();
            renderFolders();renderPrompts();
            await new Promise(requestAnimationFrame);
            const initial=performance.now()-begin;
            const samples=[];
            for(let index=0;index<20;index++) {
                const start=performance.now();
                searchInput.value=index%2===0?'Reusable':'Unique topic 0.';
                searchInput.dispatchEvent(new Event('input',{bubbles:true}));
                await new Promise(requestAnimationFrame);
                samples.push(performance.now()-start);
                if(document.querySelectorAll('.prompt-card').length>100) throw new Error('Rendering exceeded the 100-card bound');
            }
            const sorted=[...samples].sort((a,b)=>a-b);
            return {...spec,initial_workspace_render_and_frame_ms:initial,search_and_frame:{samples_ms:samples,median_ms:sorted[10],p95_ms:sorted[18]},cards_after_search:document.querySelectorAll('.prompt-card').length};
        },spec);
        cases.push(result);
    }
    if(errors.length) throw new Error(errors.join('\n'));
    console.log(JSON.stringify({schema_version:1,source_sha256:candidate.source_sha256,environment:{node:process.version,platform:process.platform,architecture:process.arch,memory_bytes:os.totalmem(),cpu:os.cpus()[0]?.model||null},browser:browser.version(),cases,limitations:'Chromium with stubbed IPC, warm fonts/cache, selected-folder search, one frame callback after synchronous rendering; not native Tauri launch, compositor paint, IPC or screen-reader acceptance.'},null,2));
} finally { await browser.close(); }
