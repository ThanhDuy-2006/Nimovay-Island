param([Parameter(Mandatory=$true)][string]$OutDir)
$ErrorActionPreference = 'Stop'
$vswhere = 'C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path -LiteralPath $vswhere)) {
    throw "vswhere.exe not found at $vswhere"
}
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'MSVC x64 build tools are required for Taskbar TAP' }
$vcvars = Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
if (-not (Test-Path -LiteralPath $vcvars)) {
    throw "vcvars64.bat not found at $vcvars"
}

$source = Join-Path $PSScriptRoot 'tap.cpp'
$defFile = Join-Path $PSScriptRoot 'tap.def'
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$resolvedOut = (Resolve-Path -LiteralPath $OutDir).Path
$objDir = Join-Path $resolvedOut 'obj'
New-Item -ItemType Directory -Force -Path $objDir | Out-Null

$outDll = Join-Path $resolvedOut 'island-taskbar-tap.dll'
$objFile = Join-Path $objDir 'tap.obj'
$implibFile = Join-Path $objDir 'island-taskbar-tap.lib'

# All paths are fixed input paths; no user data or arbitrary shell fragments.
$batch = Join-Path $objDir 'build-tap.cmd'
$lines = @(
    '@echo off',
    ('call "{0}" >nul' -f $vcvars),
    'if errorlevel 1 exit /b 1',
    ('cl /nologo /std:c++20 /EHsc /O2 /MT /LD /W3 /DUNICODE /D_UNICODE /DNOMINMAX "{0}" /Fo"{1}" /Fe"{2}" /link /DEF:"{3}" /IMPLIB:"{4}" user32.lib gdi32.lib shell32.lib ole32.lib oleaut32.lib runtimeobject.lib advapi32.lib comctl32.lib shlwapi.lib' -f $source, $objFile, $outDll, $defFile, $implibFile),
    'exit /b %errorlevel%'
)
[System.IO.File]::WriteAllLines($batch, $lines, [System.Text.Encoding]::Default)
& $batch
if ($LASTEXITCODE -ne 0) { throw "Taskbar native build failed: $LASTEXITCODE" }
if (-not (Test-Path -LiteralPath $outDll)) { throw "Expected DLL output missing: $outDll" }
