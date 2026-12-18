import zipfile
import os
import shutil

base_dir = r'C:\Users\Rzazada\.gemini\antigravity\scratch\media-gear-tracker'
zip_name = 'TechControl_FullProject.zip'
zip_path = os.path.join(base_dir, zip_name)
static_zip_path = os.path.join(base_dir, 'static', zip_name)

include_files = [
    'Cargo.toml',
    'Cargo.lock',
    'Dockerfile',
    'render.yaml',
    'render_build.sh',
    'server.py',
    'init_sqlite.py',
    'requirements.txt',
    'TECH_CONTROL_MANUAL.md',
    'TECHNICAL_DOCUMENTATION.md',
    'README.md',
    'TechControl.apk',
    'start_app.bat',
    'open_firewall.bat',
    'make_zip.py',
]

include_dirs = [
    'rust-shared',
    'rust-backend',
    'rust-frontend',
    'data',
    'static',
    os.path.join('mobile-app', 'sync-www.mjs'),
]

exclude_dir_names = {'target', 'dist', 'node_modules', '.git', '__pycache__'}

with zipfile.ZipFile(zip_path, 'w', zipfile.ZIP_DEFLATED) as z:
    for fn in include_files:
        fp = os.path.join(base_dir, fn)
        if os.path.exists(fp):
            z.write(fp, arcname=f'TechControl/{fn}')

    for item in include_dirs:
        p = os.path.join(base_dir, item)
        if os.path.isfile(p):
            rel = os.path.relpath(p, base_dir)
            z.write(p, arcname=f'TechControl/{rel}')
        elif os.path.isdir(p):
            for root, dirs, files in os.walk(p):
                dirs[:] = [d for d in dirs if d not in exclude_dir_names]
                for file in files:
                    if file.endswith('.zip'):
                        continue
                    fp = os.path.join(root, file)
                    rel = os.path.relpath(fp, base_dir)
                    z.write(fp, arcname=f'TechControl/{rel}')

shutil.copyfile(zip_path, static_zip_path)
print(f"ZIP created successfully: {os.path.getsize(zip_path)} bytes")
