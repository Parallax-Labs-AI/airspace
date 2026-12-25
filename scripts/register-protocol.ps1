param(
    [Parameter(Mandatory = $true)]
    [string] $AirspaceExecutable
)

$ErrorActionPreference = 'Stop'
$executable = Get-Item -LiteralPath $AirspaceExecutable
if ($executable.PSIsContainer -or $executable.Name -ne 'airspace.exe') {
    throw 'Specify the path to airspace.exe.'
}

$protocolKey = 'HKCU:\Software\Classes\airspace'
New-Item -Path $protocolKey -Force -Value 'URL:Airspace' | Out-Null
New-ItemProperty -LiteralPath $protocolKey -Name 'URL Protocol' -Value '' -PropertyType String -Force | Out-Null
New-Item -Path "$protocolKey\DefaultIcon" -Force -Value ('"{0}",0' -f $executable.FullName) | Out-Null
New-Item -Path "$protocolKey\shell\open\command" -Force -Value ('"{0}" "%1"' -f $executable.FullName) | Out-Null
Write-Output ('Registered airspace:// for {0}' -f $executable.FullName)

