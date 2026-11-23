"""Original format-1 portable backup made without the application's ZIP writer."""
import binascii
import hashlib
import json
import pathlib
import struct
import zipfile
import zlib

path = pathlib.Path(__file__).with_name('portable-v1-independent.zip')
if path.exists():
    raise RuntimeError('Refusing to overwrite the existing compatibility fixture')
def chunk(kind, payload):
    return struct.pack('>I', len(payload)) + kind + payload + struct.pack('>I', binascii.crc32(kind + payload))
png = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', 1, 1, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(b'\x00\x20\x40\x80\xff')) + chunk(b'IEND', b'')
prompt = {'id': 'portable-prompt', 'name': 'Independent portable fixture', 'text': 'Explain {{topic}} with an example.', 'tags': ['fixture', 'compatibility'], 'images': ['legacy.png'], 'favorite': True, 'created_at': '2026-11-09T12:00:00Z', 'updated_at': '2026-11-09T13:00:00Z'}
data = {'folders': [{'id': 'portable-folder', 'name': 'Portable fixture', 'color': '#4a90d9', 'prompts': [prompt]}], 'theme': 'light', 'shortcut': 'Ctrl+Shift+P'}
envelope = {'format': 'prompt-library-backup', 'version': 1, 'created_at': '2026-11-09T12:00:00Z', 'data': data}
with zipfile.ZipFile(path, 'x') as archive:
    for name, payload, compression in [('library.json', json.dumps(envelope).encode(), zipfile.ZIP_DEFLATED), ('attachments/legacy.png', png, zipfile.ZIP_STORED)]:
        entry = zipfile.ZipInfo(name, date_time=(2026, 11, 9, 12, 0, 0))
        entry.compress_type = compression
        entry.external_attr = 0o100600 << 16
        archive.writestr(entry, payload)
print('Fixture SHA-256:', hashlib.sha256(path.read_bytes()).hexdigest())
