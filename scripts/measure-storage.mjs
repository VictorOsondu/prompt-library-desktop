import os from 'node:os';
import { spawnSync } from 'node:child_process';
import { captureSource } from './readiness-snapshot.mjs';

const options = process.argv.slice(2);
if (options.length && (options.length !== 2 || options[0] !== '--images' || !['0', '200', '450'].includes(options[1]))) {
    process.stderr.write('Usage: node scripts/measure-storage.mjs [--images 0|200|450]\n');
    process.exit(2);
}
const images = options[1] || '0';
const candidate = captureSource(process.cwd());
const measured = spawnSync('cargo', ['test','--release','--locked','--manifest-path','src-tauri/Cargo.toml','storage::performance_tests::measure_storage_workloads','--','--ignored','--nocapture'], {
    env: { ...process.env, PROMPT_LIBRARY_BENCH_IMAGES_MB: images }, encoding: 'utf8', timeout: 600000, maxBuffer: 4 * 1024 * 1024,
});
process.stderr.write(measured.stderr || '');
if (measured.error || measured.status !== 0) {
    process.stderr.write(measured.stdout || '');
    if (measured.error) process.stderr.write(`${measured.error.message}\n`);
    process.exit(measured.status || 1);
}
const line = measured.stdout.split('\n').find(line => line.startsWith('PERFORMANCE_JSON '));
if (!line) throw new Error('The performance probe did not produce a report');
const report = JSON.parse(line.slice('PERFORMANCE_JSON '.length));
report.source_sha256 = candidate.source_sha256;
report.environment = { node:process.version, platform:process.platform, architecture:process.arch, cpu:os.cpus()[0]?.model||null, memory_bytes:os.totalmem() };
console.log(JSON.stringify(report,null,2));
