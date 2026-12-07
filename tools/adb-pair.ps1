# Pairs a phone for wireless debugging: waits until the phone's "Pair device with pairing
# code" screen shows up on the network, then runs `adb pair`, which asks for the code here.
$adb = "E:\Android\Sdk\platform-tools\adb.exe"
& $adb start-server | Out-Null
Write-Host "No celular: Depuracao sem fio > Parear dispositivo com codigo de pareamento."
Write-Host "Procurando o celular na rede..."
$address = $null
while (-not $address) {
    $line = & $adb mdns services | Select-String "_adb-tls-pairing" | Select-Object -First 1
    if ($line) { $address = ($line.ToString() -split "\s+")[-1] } else { Start-Sleep -Seconds 2 }
}
Write-Host "Celular encontrado em $address. Digite o codigo de 6 digitos que aparece no celular:"
& $adb pair $address
Write-Host ""
Write-Host "Pronto. Pode fechar esta aba."
