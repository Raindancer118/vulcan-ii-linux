Start-Process powershell -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '-NoProfile','-Command','Get-Process USBPcapCMD -EA 0 | Stop-Process -Force'
Get-ChildItem C:\Users\tom\cap | ForEach-Object { "$($_.Name) $($_.Length)" }
