# Authenticode-signs one file. Tauri runs this for the app, its helpers, the
# uninstaller and the installer (bundle.windows.signCommand), so nothing in the
# package is left out.
#
#   pwsh -File scripts/sign-windows.ps1 FILE
#
# FILEWIRL_SIGN_THUMBPRINT  a code-signing certificate in Cert:\CurrentUser\My
# FILEWIRL_TIMESTAMP_URL    RFC 3161 service (default DigiCert's)
param([Parameter(Mandatory)][string]$File)
$ErrorActionPreference = 'Stop'
if (-not $env:FILEWIRL_SIGN_THUMBPRINT) { throw 'Set FILEWIRL_SIGN_THUMBPRINT' }
$url = if ($env:FILEWIRL_TIMESTAMP_URL) { $env:FILEWIRL_TIMESTAMP_URL } else { 'http://timestamp.digicert.com' }
$signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" |
  Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $signtool) { throw 'signtool.exe is missing: install the Windows SDK' }
# Timestamp services fail now and then; an untimestamped signature dies with the certificate.
foreach ($attempt in 1..4) {
  & $signtool.FullName sign /sha1 $env:FILEWIRL_SIGN_THUMBPRINT /fd SHA256 /tr $url /td SHA256 /d 'Filewirl Studio' /du 'https://filewirl.app' $File
  if ($LASTEXITCODE -eq 0) { exit 0 }
  Start-Sleep (5 * $attempt)
}
throw "Could not sign $File"
