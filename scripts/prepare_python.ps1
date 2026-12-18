# Prepara um Python embutido (offline) para o instalador. Rodar no CI/Windows ANTES de `tauri build`.
# Resultado: src-tauri/resources/python-runtime  (python.exe + Presidio + spaCy + modelo pt)
$ErrorActionPreference = "Stop"
$ver  = "3.12.8"
$dest = Join-Path $PSScriptRoot "..\src-tauri\resources\python-runtime"
New-Item -ItemType Directory -Force $dest | Out-Null

$zip = Join-Path $env:TEMP "python-embed.zip"
Invoke-WebRequest "https://www.python.org/ftp/python/$ver/python-$ver-embed-amd64.zip" -OutFile $zip
Expand-Archive $zip -DestinationPath $dest -Force

# habilita site-packages no Python embutido
$pth = Get-ChildItem $dest -Filter "python*._pth" | Select-Object -First 1
(Get-Content $pth.FullName) -replace "#import site", "import site" | Set-Content $pth.FullName
Add-Content $pth.FullName "Lib\site-packages"

# pip
$getpip = Join-Path $env:TEMP "get-pip.py"
Invoke-WebRequest "https://bootstrap.pypa.io/get-pip.py" -OutFile $getpip
& "$dest\python.exe" $getpip --no-warn-script-location

# bibliotecas + modelo de português (ficam dentro do instalador: nada é baixado na instalação)
& "$dest\python.exe" -m pip install --no-warn-script-location presidio-analyzer spacy
& "$dest\python.exe" -m spacy download pt_core_news_sm
Write-Host "Python embutido pronto em $dest"
