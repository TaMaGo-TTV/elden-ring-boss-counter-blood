# Baut EldenRingBossCounter-Blood.exe neu. Braucht Blood und clang in %USERPROFILE%\.blood
# sowie die Visual Studio Build Tools (C++).
$blood = Join-Path $env:USERPROFILE '.blood'
$env:BLOOD_CC = Join-Path $blood 'llvm\bin\clang.exe'
Push-Location $PSScriptRoot
try {
    & (Join-Path $blood 'bin\blood.exe') check --all-errors
    if ($LASTEXITCODE -eq 0) {
        & (Join-Path $blood 'bin\blood.exe') build erbc.main -o EldenRingBossCounter-Blood.exe
    }
} finally { Pop-Location }
