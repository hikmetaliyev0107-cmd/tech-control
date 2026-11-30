import zipfile
import os
import shutil

base_dir = r'C:\Users\Rzazada\.gemini\antigravity\scratch\media-gear-tracker'
zip_name = 'TechControl_FullProject.zip'
zip_path = os.path.join(base_dir, zip_name)
static_zip_path = os.path.join(base_dir, 'static', zip_name)

include_files = [
    'server.py',
    'init_sqlite.py',
    'requirements.txt',
    'Dockerfile',
    'render.yaml',
    'build_apk.py',
    'customize_apk.py',
    'test_system.py',
    'TECH_CONTROL_MANUAL.md',
    'TECHNICAL_DOCUMENTATION.md',
    'README.md',
    'TechControl.apk',
    'start_app.bat',
    'open_firewall.bat'
]

with zipfile.ZipFile(zip_path, 'w', zipfile.ZIP_DEFLATED) as z:
    for fn in include_files:
        fp = os.path.join(base_dir, fn)
        if os.path.exists(fp):
            z.write(fp, arcname=f'TechControl/{fn}')
    
    data_dir = os.path.join(base_dir, 'data')
    if os.path.exists(data_dir):
        for root, dirs, files in os.walk(data_dir):
            for file in files:
                fp = os.path.join(root, file)
                rel = os.path.relpath(fp, base_dir)
                z.write(fp, arcname=f'TechControl/{rel}')
                
    static_dir = os.path.join(base_dir, 'static')
    if os.path.exists(static_dir):
        for root, dirs, files in os.walk(static_dir):
            for file in files:
                if file.endswith('.zip'): continue
                fp = os.path.join(root, file)
                rel = os.path.relpath(fp, base_dir)
                z.write(fp, arcname=f'TechControl/{rel}')

shutil.copyfile(zip_path, static_zip_path)
print(f"ZIP created successfully: {os.path.getsize(zip_path)} bytes")
