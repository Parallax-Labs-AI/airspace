from pathlib import Path
import shutil, struct, subprocess, zipfile, sys

root = Path(__file__).resolve().parent.parent
bundle = Path(sys.argv[1]).resolve() if len(sys.argv)>1 else root / 'target' / 'airspace'
out = root / 'target' / 'Airspace-0.158.2-Setup.exe'
stub = root / 'target' / 'airspace-installer-stub.exe'
archive = root / 'target' / 'airspace-installer-payload.zip'
csc = Path(r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe')
required = ['airspace.exe', 'airspace.dll', 'libcef.dll', 'resources.pak']
for name in required:
    if not (bundle / name).is_file():
        raise SystemExit(f'Missing bundle file: {name}')
subprocess.run([str(csc), '/nologo', '/target:winexe', '/platform:x64', '/optimize+', '/win32icon:' + str(root/'src/assets/airspace.ico'), '/r:System.Windows.Forms.dll', '/r:System.Drawing.dll', '/r:System.IO.Compression.dll', '/r:System.IO.Compression.FileSystem.dll', '/r:Microsoft.CSharp.dll', '/out:' + str(stub), str(root/'scripts/installer.cs')], check=True)
excluded = {'.pdb', '.lib'}
with zipfile.ZipFile(archive, 'w', allowZip64=True) as z:
    for path in sorted(bundle.rglob('*')):
        if not path.is_file() or path.suffix.lower() in excluded or path.name in {'CMakeLists.txt', 'archive.json'}:
            continue
        name = path.relative_to(bundle).as_posix()
        if name.split('/')[0].lower() in {'models', 'llama'}:
            continue
        print('Adding', name, flush=True)
        z.write(path, name, compress_type=zipfile.ZIP_STORED if path.suffix.lower() == '.gguf' else zipfile.ZIP_DEFLATED, compresslevel=1)
    z.write(stub, 'uninstall.exe', compress_type=zipfile.ZIP_DEFLATED)
with out.open('wb') as dest, stub.open('rb') as source:
    shutil.copyfileobj(source, dest, 1024*1024)
    offset = dest.tell()
    with archive.open('rb') as source:
        shutil.copyfileobj(source, dest, 1024*1024)
    dest.write(struct.pack('<q', offset) + b'AIRSPACEZIP01')
archive.unlink()
print(f'Built {out} ({out.stat().st_size:,} bytes)', flush=True)
