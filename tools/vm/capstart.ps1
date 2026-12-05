param([string]$name = 'cap')
New-Item -ItemType Directory -Force C:\Users\tom\cap | Out-Null
foreach ($i in 1..4) {
  Start-Process 'C:\Program Files\USBPcap\USBPcapCMD.exe' -Verb RunAs -WindowStyle Hidden -ArgumentList "-d","\\.\USBPcap$i","-A","-s","65535","-o","C:\Users\tom\cap\$name-$i.pcap"
}
Start-Sleep 2
Get-Process USBPcapCMD -EA 0 | ForEach-Object { "pcap pid $($_.Id)" }
