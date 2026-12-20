# Local Windows UI. No credentials in arguments, terminal output or chat.
param([switch]$TestUI)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
$form = New-Object Windows.Forms.Form
$form.Text = 'Пыльный перегон  |  Epic Online Services'
$form.ClientSize = [Drawing.Size]::new(622,460)
$form.StartPosition = 'CenterScreen'
$form.FormBorderStyle = 'FixedDialog'
$form.MaximizeBox = $false
$form.Font = [Drawing.Font]::new('Segoe UI',10)
$form.AutoScaleMode = 'Dpi'
function Add-RailLabel([string]$Caption,[int]$X,[int]$Y,[int]$W,[int]$H) {
    $item = [Windows.Forms.Label]::new()
    $item.Text = $Caption
    $item.SetBounds($X,$Y,$W,$H)
    $form.Controls.Add($item)
    return $item
}
$title = Add-RailLabel 'Desert Rail    /    Windows + Android' 24 18 568 36
$title.Font = [Drawing.Font]::new('Segoe UI',15,[Drawing.FontStyle]::Bold)
$null = Add-RailLabel "Epic Developer Portal → Product Settings → SDK Download & Credentials.`nВыбери игровой клиент DesertRailGame и одно тестовое окружение." 24 63 580 52
$boxes = [ordered]@{}
$y = 120
foreach ($key in @('ProductId','SandboxId','DeploymentId','ClientId','ClientSecret')) {
    $null = Add-RailLabel ($key -creplace '([a-z])([A-Z])','$1 $2') 24 ($y+3) 132 28
    $box = [Windows.Forms.TextBox]::new()
    $box.SetBounds(160,$y,434,30)
    $box.UseSystemPasswordChar = $key -eq 'ClientSecret'
    $boxes[$key] = $box
    $form.Controls.Add($box)
    $y += 40
}
$notice = Add-RailLabel "Данные сохранятся на этом ПК и войдут в тестовый APK. Не публикуй его.`nИспользуй только игровой клиент. Ключ шифрования создастся автоматически." 24 327 580 60
$save = [Windows.Forms.Button]::new()
$save.SetBounds(378,398,216,40)
$save.Text = 'Сохранить для ПК и Android'
$form.Controls.Add($save)
$cancel = [Windows.Forms.Button]::new()
$cancel.SetBounds(24,398,115,40)
$cancel.Text = 'Отмена'
$cancel.DialogResult = 'Cancel'
$form.Controls.Add($cancel)
$form.CancelButton = $cancel
$save.Add_Click({
    $fields = @{}
    foreach ($key in $boxes.Keys) {
        $fields[$key] = $boxes[$key].Text.Trim()
        if ($fields[$key] -notmatch '^[A-Za-z0-9._+/~-]{6,160}\z') {
            $notice.Text = "Проверь поле $key. Вставь только значение из портала Epic."
            $notice.ForeColor = [Drawing.Color]::DarkRed
            [void]$boxes[$key].Focus()
            return
        }
    }
    try {
        $profile = Join-Path $PSScriptRoot '..\Config\Android\AndroidEngine.ini'
        if ((Test-Path -LiteralPath $profile) -and ([IO.File]::ReadAllText($profile) -match 'EncryptionKey="([0-9a-f]{64})"')) {
            $fields.EncryptionKey = $Matches[1]
        } else {
            $bytes = New-Object byte[] 32
            $rng = [Security.Cryptography.RandomNumberGenerator]::Create()
            try { $rng.GetBytes($bytes) } finally { $rng.Dispose() }
            $fields.EncryptionKey = [BitConverter]::ToString($bytes).Replace('-','')
        }
        foreach ($check in @($true,$false)) {
            foreach ($androidTarget in @($true,$false)) {
                & "$PSScriptRoot\ConfigureEOS.ps1" -LocalFields $fields -Android:$androidTarget -CheckOnly:$check | Out-Null
            }
        }
        $form.DialogResult = 'OK'
        $form.Close()
    } catch {
        $notice.Text = 'Не удалось сохранить. Проверь Client ID и доступ к локальным настройкам.'
        $notice.ForeColor = [Drawing.Color]::DarkRed
    } finally { $fields.Clear() }
})
$form.Add_Shown({$form.Activate();[void]$boxes.ProductId.Focus()})
try {
    if ($TestUI) { Write-Output "Fields: $($boxes.Count)"; return }
    if ($form.ShowDialog() -eq 'OK') { Write-Output 'Profiles saved' }
    else { Write-Output 'Cancelled' }
} finally { $form.Dispose() }
