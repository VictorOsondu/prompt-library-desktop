import { test } from 'node:test';
import assert from 'node:assert/strict';
import { reviewAudit } from './check-dependency-policy.mjs';
const now = new Date('2026-11-10T12:00:00Z');
const clean = () => ({ vulnerabilities: { found: false, count: 0, list: [] }, warnings: {} });
const policy = reviews => ({ schema_version: 1, reviewed_on: '2026-11-10', expires_on: '2026-12-10', reviews });
const scopes = packages => [{ target: 'macOS', packages }, { target: 'Windows', packages: [] }];
const warning = (name, version, id) => ({ package: { name, version }, advisory: { id } });

test('dependency policy rejects vulnerability findings and incomplete reports', () => {
    assert.ok(reviewAudit(clean(), scopes([]), policy([]), now).passed);
    assert.ok(!reviewAudit({ warnings: {} }, scopes([]), policy([]), now).passed);
    const audit = clean(); audit.vulnerabilities = { found: true, count: 1, list: [{}] };
    assert.ok(!reviewAudit(audit, scopes([]), policy([]), now).passed);
});

test('known soundness reviews depend on platform absence and disabled features', () => {
    const audit = clean();
    audit.warnings.unsound = [warning('rand', '0.7.3', 'rand-review'), warning('glib', '0.18.5', 'glib-review')];
    const reviews = policy([
        { id: 'rand-review', kind: 'unsound', package: 'rand', version: '0.7.3', condition: 'rand_without_log' },
        { id: 'glib-review', kind: 'unsound', package: 'glib', version: '0.18.5', condition: 'inactive' },
    ]);
    const selected = scopes([{ name: 'rand', version: '0.7.3', features: ['std'] }]);
    assert.ok(reviewAudit(audit, selected, reviews, now).passed);
    selected[1].packages.push({ name: 'rand', version: '0.7.3', features: ['std', 'log'] });
    assert.ok(!reviewAudit(audit, selected, reviews, now).passed);
    selected[1].packages = [{ name: 'glib', version: '0.18.5', features: [] }];
    assert.ok(!reviewAudit(audit, selected, reviews, now).passed);
});

test('warning reviews match exact IDs, kinds, packages and versions', () => {
    const audit = clean(); audit.warnings.unmaintained = [warning('helper', '1.0.0', 'reviewed')];
    const reviews = policy([{ id: 'reviewed', kind: 'unmaintained', package: 'helper', version: '1.0.0', condition: 'maintenance' }]);
    assert.ok(reviewAudit(audit, scopes([]), reviews, now).passed);
    for (const key of ['id', 'kind', 'package', 'version']) {
        const changed = structuredClone(reviews); changed.reviews[0][key] = 'different';
        assert.ok(!reviewAudit(audit, scopes([]), changed, now).passed, key);
    }
    audit.warnings.unsound = audit.warnings.unmaintained; delete audit.warnings.unmaintained;
    reviews.reviews[0].kind = 'unsound';
    assert.ok(!reviewAudit(audit, scopes([]), reviews, now).passed);
});

test('maintenance reviews expire and cannot silently span invalid or extended dates', () => {
    const audit = clean(); audit.warnings.unmaintained = [warning('helper', '1.0.0', 'reviewed')];
    const reviews = policy([{ id: 'reviewed', kind: 'unmaintained', package: 'helper', version: '1.0.0', condition: 'maintenance' }]);
    assert.ok(!reviewAudit(audit, scopes([]), reviews, new Date('2026-12-10T00:00:00Z')).passed);
    for (const expires_on of ['2027-12-10', '2026-02-30', 'invalid']) assert.ok(!reviewAudit(audit, scopes([]), { ...reviews, expires_on }, now).passed);
    assert.ok(!reviewAudit(audit, scopes([]), reviews, new Date('2026-11-09T00:00:00Z')).passed);
});

test('security floors, patched Tokio branches and known yanked versions are enforced', () => {
    const cases = [
        ['libsqlite3-sys', '0.38.2', false], ['libsqlite3-sys', '0.39.1', true],
        ['zip', '8.6.0', false], ['zip', '9.0.4', false], ['zip', '9.0.5', true],
        ['quick-xml', '0.39.2', false], ['quick-xml', '0.41.0', true],
        ['anyhow', '1.0.102', false], ['anyhow', '1.0.104', true],
        ['tokio', '1.50.0', false], ['tokio', '1.51.6', true], ['tokio', '1.52.4', false], ['tokio', '1.54.1', true],
        ['async-executor', '1.14.0', false], ['async-executor', '1.14.1', true],
        ['clipboard-win', '5.4.1', false], ['clipboard-win', '5.4.3', true],
    ];
    for (const [name, version, expected] of cases) assert.equal(reviewAudit(clean(), scopes([{ name, version, features: [] }]), policy([]), now).passed, expected, `${name} ${version}`);
});
