param(
  [string]$BaseUrl = "http://127.0.0.1:8787"
)

$ErrorActionPreference = "Stop"

function Request {
  param([string]$Method, [string]$Path, $Body = $null)
  $arguments = @{
    Uri = "$BaseUrl$Path"
    Method = $Method
    SkipHttpErrorCheck = $true
    UseBasicParsing = $true
  }
  if ($null -ne $Body) {
    $arguments.ContentType = "application/json"
    $arguments.Body = $Body | ConvertTo-Json -Depth 6 -Compress
  }
  Invoke-WebRequest @arguments
}

function Json($Response) {
  if ([string]::IsNullOrWhiteSpace($Response.Content)) { return $null }
  $Response.Content | ConvertFrom-Json
}

function Assert([bool]$Condition, [string]$Message) {
  if (-not $Condition) { throw "ASSERTION FAILED: $Message" }
}

$health = Json (Request GET "/health")
Assert ($health.database -eq "ok") "database readiness"
$config = Json (Request GET "/api/v1/auth/config")
Assert ($config.authMode -eq "trusted" -and $config.user.role -eq "admin") "trusted auth config"
Assert ((Request POST "/api/v1/auth/login" @{ username = "admin"; password = "unused-password" }).StatusCode -eq 400) "login disabled"

$import = Json (Request POST "/api/v1/library/roots" @{ path = "/media" })
Assert ($import.indexedCount -ge 1) "tokenless library import"
$page = Json (Request GET "/api/v1/media?offset=0&limit=20")
Assert ($page.total -ge 1) "tokenless media list"
$media = $page.items | Select-Object -First 1
$thumbnail = Request GET $media.thumbnailUrl
Assert ($thumbnail.StatusCode -eq 200 -and ($thumbnail.Headers["Content-Type"] -join "") -match "image/jpeg") "tokenless thumbnail"

$favorite = Json (Request PATCH "/api/v1/media/$($media.id)/favorite" @{
  favorite = (-not $media.favorite)
  expectedVersion = $media.version
})
Assert ($favorite.version -eq ($media.version + 1)) "trusted write"
$trash = Json (Request POST "/api/v1/media/$($media.id)/trash" @{ expectedVersion = $favorite.version })
$trashPage = Json (Request GET "/api/v1/media?trashedOnly=true&offset=0&limit=20")
Assert ($trashPage.total -ge 1) "trusted recycle bin"
$restore = Json (Request POST "/api/v1/media/$($media.id)/restore" @{ expectedVersion = $trash.version })
Assert ($restore.version -eq ($trash.version + 1)) "trusted restore"

[pscustomobject]@{
  health = $health.status
  authMode = $config.authMode
  indexed = $import.indexedCount
  thumbnailBytes = $thumbnail.RawContentLength
  restoredVersion = $restore.version
}
