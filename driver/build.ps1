# Builds and test-signs KCPUTemp.sys with the WDK headers from the Windows SDK/WDK install. Run from a VS developer prompt.
$ErrorActionPreference = "Stop"
$kit = "${env:ProgramFiles(x86)}\Windows Kits\10"
$v = (Get-ChildItem "$kit\Include" | Where-Object { Test-Path "$($_.FullName)\km\ntddk.h" } | Sort-Object Name -Descending | Select-Object -First 1).Name
if (-not $v) { throw "WDK headers not found" }
cl /nologo /kernel /GS- /Gz /W3 /O2 /I"$kit\Include\$v\km" /I"$kit\Include\$v\shared" /D_AMD64_ /DAMD64 /D_WIN64 /DNTDDI_VERSION=0x0A000000 /c kcputemp.c
link /nologo /driver /subsystem:native /entry:DriverEntry /nodefaultlib /out:KCPUTemp.sys kcputemp.obj ntoskrnl.lib hal.lib wdmsec.lib BufferOverflowFastFailK.lib /LIBPATH:"$kit\Lib\$v\km\x64"
# throw-away certificate: the private key stays on the build machine and is never published
$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=Kern Test Signing" -CertStoreLocation Cert:\CurrentUser\My
Export-Certificate -Cert $cert -FilePath KCPUTemp.cer | Out-Null
$st = Get-ChildItem "$kit\bin\$v\x64\signtool.exe" | Select-Object -First 1
& $st.FullName sign /fd sha256 /sha1 $cert.Thumbprint /s My KCPUTemp.sys
Remove-Item $cert.PSPath
