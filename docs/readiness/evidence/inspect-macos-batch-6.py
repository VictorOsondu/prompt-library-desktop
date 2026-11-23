import hashlib, json, pathlib, plistlib, subprocess, tempfile

def sha(path): return hashlib.sha256(path.read_bytes()).hexdigest()
def run(args):
    result=subprocess.run(args,capture_output=True,text=True)
    if result.returncode: raise RuntimeError(f'{args[0]} failed: {result.stderr}')
    return result.stdout + result.stderr

def inspect(app):
    info=plistlib.loads((app/'Contents/Info.plist').read_bytes())
    assert info['CFBundleIdentifier']=='com.promptlibrary.desktop'
    assert info['CFBundleShortVersionString']=='1.0.0'
    binary=app/'Contents/MacOS'/info['CFBundleExecutable']
    assert (app/'Contents/Resources/licenses/LICENSE.txt').read_bytes()==(root/'LICENSE').read_bytes()
    assert (app/'Contents/Resources/licenses/NOTICE.txt').read_bytes()==(root/'NOTICE').read_bytes()
    assert b'PROMPT_LIBRARY_TEST_' not in binary.read_bytes()
    assert b'Independent portable fixture' not in binary.read_bytes()
    assert b'sqlite-upgrade-failure-' not in binary.read_bytes()
    verification=run(['codesign','--verify','--deep','--strict',str(app)])
    identity=run(['codesign','-dv','--verbose=2',str(app)])
    assert 'Signature=adhoc' in identity
    assert 'Info.plist=not bound' not in identity
    manifest=[]
    for path in sorted(app.rglob('*')):
        if path.is_symlink(): manifest.append({'path':str(path.relative_to(app)),'symlink':str(path.readlink())})
        elif path.is_file(): manifest.append({'path':str(path.relative_to(app)),'sha256':sha(path)})
    return {'identifier':info['CFBundleIdentifier'],'version':info['CFBundleShortVersionString'],'executable_sha256':sha(binary),'architecture':run(['file',str(binary)]).strip(),'resource_verification_exit_code':0,'resource_verification':verification,'identity':identity,'files':manifest,'manifest_sha256':hashlib.sha256(json.dumps(manifest,sort_keys=True).encode()).hexdigest(),'test_environment_hooks_present':False,'project_license_resources_match_source':True,'test_compatibility_fixtures_present':False}

root=pathlib.Path.cwd()
app=root/'src-tauri/target/release/bundle/macos/Prompt Library Desktop.app'
dmg=root/'src-tauri/target/release/bundle/dmg/Prompt Library Desktop_1.0.0_aarch64.dmg'
app_record=inspect(app)
image_check=run(['hdiutil','verify',str(dmg)])
with tempfile.TemporaryDirectory(prefix='prompt-library-inspection-') as directory:
    mount=pathlib.Path(directory)/'mount'
    mount.mkdir()
    attached=False
    try:
        run(['hdiutil','attach',str(dmg),'-readonly','-nobrowse','-mountpoint',str(mount)])
        attached=True
        apps=list(mount.glob('*.app'))
        assert len(apps)==1
        mounted=inspect(apps[0])
        assert mounted['manifest_sha256']==app_record['manifest_sha256']
    finally:
        if attached: run(['hdiutil','detach',str(mount)])
record={'app':str(app.relative_to(root)),'app_inspection':app_record,'dmg':str(dmg.relative_to(root)),'dmg_sha256':sha(dmg),'hdiutil_verify':image_check,'mounted_resources_match_app':True,'mount_detached':True,'scope':'Local macOS arm64 build, ad hoc resource sealing and read-only container inspection. No app launched or installed. No Developer ID, notarization, Gatekeeper or clean-machine acceptance implied.'}
(root/'docs/readiness/evidence/macos-artifacts-batch-6.json').write_text(json.dumps(record,indent=2)+'\n')
print(json.dumps({'identifier':app_record['identifier'],'version':app_record['version'],'strict_codesign_exit_code':0,'dmg_sha256':record['dmg_sha256'],'mounted_resources_match_app':True,'mount_detached':True}))
