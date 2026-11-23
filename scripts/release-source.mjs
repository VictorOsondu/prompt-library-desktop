import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { appendFileSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const sha = value => createHash('sha256').update(value).digest('hex');
const validCommit = value => typeof value === 'string' && value.length === 40 && /^[a-f0-9]{40}$/.test(value);
const validTag = tag => typeof tag === 'string' && /^v\d+\.\d+\.\d+$/.test(tag) && !tag.includes('\n');
const gitAt = cwd => (...args) => execFileSync('git', args, { cwd, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 }).trim();

export function resolveReleaseSource(cwd, tag, eventName, eventSha) {
    if (!validTag(tag)) throw new Error('Choose an exact stable release tag such as v1.0.0.');
    if (!['push', 'workflow_dispatch'].includes(eventName)) throw new Error('Unsupported release event.');
    const git = gitAt(cwd);
    const ref = `refs/tags/${tag}`;
    const commit = git('rev-parse', '--verify', `${ref}^{commit}`);
    const tagObject = git('rev-parse', '--verify', ref);
    if (!validCommit(commit) || !validCommit(tagObject)) throw new Error('Invalid release object.');
    if (eventName === 'push') {
        if (!validCommit(eventSha) || git('rev-parse', '--verify', `${eventSha}^{commit}`) !== commit) {
            throw new Error('The release tag moved away from the push event commit.');
        }
    }
    git('merge-base', '--is-ancestor', commit, 'refs/remotes/origin/main');
    const version = JSON.parse(git('show', `${commit}:package.json`)).version;
    if (tag !== `v${version}`) throw new Error('Release tag and selected source version disagree.');
    // Do not trim: this digest must cover the exact lockfile bytes in the commit.
    const lock = execFileSync('git', ['show', `${commit}:src-tauri/Cargo.lock`], { cwd, maxBuffer: 16 * 1024 * 1024 });
    return { schema_version: 1, tag, commit, tag_object: tagObject, version, lock_sha256: sha(lock) };
}

export function assertReleaseCheckout(cwd, expectedCommit) {
    if (!validCommit(expectedCommit) || gitAt(cwd)('rev-parse', 'HEAD') !== expectedCommit) {
        throw new Error('This job is not using the resolved release commit.');
    }
}

export function inspectReleaseSource(source, version, lockBytes, expectedCommit) {
    if (!validCommit(expectedCommit) || !validTag(source?.tag) || source.schema_version !== 1 ||
        source.commit !== expectedCommit || !validCommit(source.tag_object) ||
        source.version !== version || source.tag !== `v${version}` || source.lock_sha256 !== sha(lockBytes)) {
        throw new Error('Release source record does not match this commit, version and lockfile.');
    }
}

export function verifyRemoteReleaseSource(source, repository, request = endpoint => JSON.parse(execFileSync('gh', ['api', endpoint], { encoding: 'utf8', maxBuffer: 1024 * 1024 }))) {
    if (!validTag(source?.tag) || !validCommit(source.commit) || !validCommit(source.tag_object) ||
        typeof repository !== 'string' || repository.includes('\n') ||
        !/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(repository) ||
        repository.split('/').some(part => part === '.' || part === '..')) throw new Error('Invalid remote release identity.');
    const base = `repos/${repository}/git`;
    const ref = request(`${base}/ref/tags/${source.tag}`);
    if (ref?.ref !== `refs/tags/${source.tag}` || ref.object?.sha !== source.tag_object) {
        throw new Error('The remote release tag changed. Stop and review the release.');
    }
    let object = ref.object;
    const seen = new Set();
    for (let depth = 0; depth < 8; depth++) {
        if (!validCommit(object?.sha) || seen.has(object.sha)) break;
        seen.add(object.sha);
        if (object.type === 'commit') {
            if (object.sha !== source.commit) break;
            return;
        }
        if (object.type !== 'tag') break;
        const annotated = request(`${base}/tags/${object.sha}`);
        if (annotated?.sha !== object.sha) break;
        object = annotated.object;
    }
    throw new Error('The remote tag does not resolve to the verified release commit.');
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    try {
        const command = process.argv[2];
        if (command === 'resolve') {
            const source = resolveReleaseSource(process.cwd(), process.env.RELEASE_TAG, process.env.GITHUB_EVENT_NAME, process.env.GITHUB_SHA);
            writeFileSync('release-source.json', JSON.stringify(source, null, 2) + '\n', { flag: 'wx' });
            if (!process.env.GITHUB_OUTPUT) throw new Error('Missing workflow output file.');
            appendFileSync(process.env.GITHUB_OUTPUT, `commit=${source.commit}\n`);
            console.log(JSON.stringify(source));
        } else if (command === 'check') {
            assertReleaseCheckout(process.cwd(), process.env.RELEASE_COMMIT);
        } else if (command === 'check-remote') {
            const source = JSON.parse(readFileSync('release-assets/release-source.json', 'utf8'));
            assertReleaseCheckout(process.cwd(), process.env.RELEASE_COMMIT);
            inspectReleaseSource(source, JSON.parse(readFileSync('package.json', 'utf8')).version, readFileSync('src-tauri/Cargo.lock'), process.env.RELEASE_COMMIT);
            verifyRemoteReleaseSource(source, process.env.GH_REPO);
        } else throw new Error('Choose resolve, check or check-remote.');
    } catch (error) { console.error(error.message); process.exitCode = 1; }
}
