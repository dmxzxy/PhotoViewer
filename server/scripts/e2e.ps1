param(
  [string]$BaseUrl = "http://127.0.0.1:8787",
  [Parameter(Mandatory = $true)][string]$AdminPassword,
  [Parameter(Mandatory = $true)][string]$MediaHostPath
)

$ErrorActionPreference = "Stop"
$EditorPassword = "editor-password-2026"
$ViewerPassword = "viewer-password-2026"

function Request {
  param([string]$Method, [string]$Path, [hashtable]$Headers = @{}, $Body = $null)
  $arguments = @{
    Uri = "$BaseUrl$Path"
    Method = $Method
    Headers = $Headers
    SkipHttpErrorCheck = $true
    UseBasicParsing = $true
  }
  if ($null -ne $Body) {
    $arguments.ContentType = "application/json"
    $arguments.Body = $Body | ConvertTo-Json -Depth 8 -Compress
  }
  Invoke-WebRequest @arguments
}

function Json($Response) {
  if ([string]::IsNullOrWhiteSpace($Response.Content)) { return $null }
  $Response.Content | ConvertFrom-Json
}

function Bearer([string]$Token) { @{ Authorization = "Bearer $Token" } }

function Assert([bool]$Condition, [string]$Message) {
  if (-not $Condition) { throw "ASSERTION FAILED: $Message" }
}

function LoadPage([hashtable]$Headers) {
  Json (Request GET "/api/v1/media?offset=0&limit=20" $Headers)
}

$health = $null
for ($attempt = 0; $attempt -lt 30; $attempt++) {
  try {
    $health = Invoke-RestMethod "$BaseUrl/health"
    break
  } catch {
    Start-Sleep -Milliseconds 500
  }
}
Assert ($null -ne $health) "server health check"
Assert ((Request GET "/api/v1/media").StatusCode -eq 401) "unauthenticated media access"
Assert ((Request POST "/api/v1/auth/login" @{} @{ username = "admin"; password = "wrong-password" }).StatusCode -eq 401) "invalid password"
for ($attempt = 0; $attempt -lt 5; $attempt++) {
  Assert ((Request POST "/api/v1/auth/login" @{} @{ username = "rate-limit-probe"; password = "wrong-password" }).StatusCode -eq 401) "rate limit failure $attempt"
}
Assert ((Request POST "/api/v1/auth/login" @{} @{ username = "rate-limit-probe"; password = "wrong-password" }).StatusCode -eq 429) "login rate limit"

$adminLogin = Json (Request POST "/api/v1/auth/login" @{} @{ username = "admin"; password = $AdminPassword })
$admin = Bearer $adminLogin.token
Assert ($adminLogin.user.role -eq "admin") "bootstrap admin role"
$import = Json (Request POST "/api/v1/library/roots" $admin @{ path = "/media" })
Assert ($import.indexedCount -eq 2) "initial image and video import"

$page = LoadPage $admin
$image = $page.items | Where-Object mediaType -eq "image" | Select-Object -First 1
$video = $page.items | Where-Object mediaType -eq "video" | Select-Object -First 1
Assert ($page.total -eq 2 -and $null -ne $image -and $null -ne $video) "initial media list"
Assert ($video.thumbnailUrl -match "/thumbnail\?v=") "versioned video thumbnail URL"

$imageThumb = Request GET "$($image.thumbnailUrl)&access_token=$($adminLogin.token)"
$videoThumb = Request GET "$($video.thumbnailUrl)&access_token=$($adminLogin.token)"
Assert ($imageThumb.StatusCode -eq 200 -and ($imageThumb.Headers["Content-Type"] -join "") -match "image/jpeg") "image thumbnail"
Assert ($videoThumb.StatusCode -eq 200 -and ($videoThumb.Headers["Content-Type"] -join "") -match "image/jpeg" -and $videoThumb.RawContentLength -gt 100) "video thumbnail"
$range = Request GET $video.contentUrl @{ Authorization = "Bearer $($adminLogin.token)"; Range = "bytes=0-31" }
Assert ($range.StatusCode -eq 206 -and $range.RawContentLength -eq 32) "video HTTP Range"

$mediaDirectory = (Resolve-Path -LiteralPath $MediaHostPath).Path
$incrementalPath = Join-Path $mediaDirectory "incremental.png"
Copy-Item -LiteralPath (Join-Path $mediaDirectory "sample-image.png") -Destination $incrementalPath -Force
$added = $null
for ($attempt = 0; $attempt -lt 40; $attempt++) {
  Start-Sleep -Milliseconds 300
  $candidate = LoadPage $admin
  if ($candidate.total -eq 3) { $added = $candidate; break }
}
Assert ($null -ne $added) "incremental add"
$incremental = $added.items | Where-Object name -eq "incremental.png" | Select-Object -First 1
$oldIncrementalVersion = $incremental.version
(Get-Item -LiteralPath $incrementalPath).LastWriteTimeUtc = [DateTime]::UtcNow.AddSeconds(2)
$modified = $null
for ($attempt = 0; $attempt -lt 40; $attempt++) {
  Start-Sleep -Milliseconds 300
  $candidate = LoadPage $admin
  $current = $candidate.items | Where-Object id -eq $incremental.id | Select-Object -First 1
  if ($current.version -gt $oldIncrementalVersion) { $modified = $current; break }
}
Assert ($null -ne $modified) "incremental modification"
Remove-Item -LiteralPath $incrementalPath
$deleted = $false
for ($attempt = 0; $attempt -lt 40; $attempt++) {
  Start-Sleep -Milliseconds 300
  if ((LoadPage $admin).total -eq 2) { $deleted = $true; break }
}
Assert $deleted "incremental delete"

$editorAccount = Json (Request POST "/api/v1/users" $admin @{ username = "editor-e2e"; password = $EditorPassword; role = "editor" })
$viewerAccount = Json (Request POST "/api/v1/users" $admin @{ username = "viewer-e2e"; password = $ViewerPassword; role = "viewer" })
Assert ((Request POST "/api/v1/users" $admin @{ username = "VIEWER-E2E"; password = $ViewerPassword; role = "viewer" }).StatusCode -eq 409) "case-insensitive duplicate username"
$roleDown = Json (Request PATCH "/api/v1/users/$($editorAccount.id)/role" $admin @{ role = "viewer" })
$roleUp = Json (Request PATCH "/api/v1/users/$($editorAccount.id)/role" $admin @{ role = "editor" })
Assert ($roleDown.role -eq "viewer" -and $roleUp.role -eq "editor") "role updates"

$editorLogin = Json (Request POST "/api/v1/auth/login" @{} @{ username = "editor-e2e"; password = $EditorPassword })
$viewerLogin = Json (Request POST "/api/v1/auth/login" @{} @{ username = "viewer-e2e"; password = $ViewerPassword })
$editor = Bearer $editorLogin.token
$viewer = Bearer $viewerLogin.token
Assert ((Request POST "/api/v1/library/roots" $editor @{ path = "/media" }).StatusCode -eq 403) "editor cannot import server root"
Assert ((Request GET "/api/v1/users" $editor).StatusCode -eq 403) "editor cannot manage users"
Assert ((LoadPage $viewer).total -eq 2) "viewer read access"
$viewerWrite = Request PATCH "/api/v1/media/$($image.id)/favorite" $viewer @{ favorite = $true; expectedVersion = $image.version }
Assert ($viewerWrite.StatusCode -eq 403) "viewer write denied"

$favorite = Json (Request PATCH "/api/v1/media/$($image.id)/favorite" $editor @{ favorite = $true; expectedVersion = $image.version })
$stale = Request PATCH "/api/v1/media/$($image.id)/favorite" $editor @{ favorite = $false; expectedVersion = $image.version }
Assert ($favorite.version -eq ($image.version + 1)) "favorite version increment"
Assert ($stale.StatusCode -eq 409) "stale version conflict"

$hostImage = Resolve-Path -LiteralPath (Join-Path $mediaDirectory "sample-image.png")
$hashBefore = (Get-FileHash -Algorithm SHA256 -LiteralPath $hostImage).Hash
$edit = Json (Request POST "/api/v1/media/$($image.id)/edits" $editor @{
  expectedVersion = $favorite.version
  operations = @{ rotation = 90; flipHorizontal = $true; flipVertical = $false; crop = @{ x = 0.1; y = 0.1; width = 0.8; height = 0.8 } }
  note = "e2e edit"
})
$edits = Json (Request GET "/api/v1/media/$($image.id)/edits" $viewer)
$hashAfter = (Get-FileHash -Algorithm SHA256 -LiteralPath $hostImage).Hash
Assert ($edit.revision -eq 1 -and $edit.mediaVersion -eq ($favorite.version + 1)) "edit revision"
Assert ($edits.Count -eq 1 -and $edits[0].operations.rotation -eq 90) "edit history read"
Assert ($hashBefore -eq $hashAfter) "original hash preserved"

$trash = Json (Request POST "/api/v1/media/$($image.id)/trash" $editor @{ expectedVersion = $edit.mediaVersion })
$afterTrash = LoadPage $viewer
$trashPage = Json (Request GET "/api/v1/media?trashedOnly=true&offset=0&limit=20" $editor)
$viewerTrash = Request GET "/api/v1/media?trashedOnly=true&offset=0&limit=20" $viewer
Assert ($afterTrash.total -eq 1 -and $trashPage.total -eq 1 -and (Test-Path -LiteralPath $hostImage)) "logical trash preserves source"
Assert ($viewerTrash.StatusCode -eq 403) "viewer cannot browse team trash"
$restore = Json (Request POST "/api/v1/media/$($image.id)/restore" $editor @{ expectedVersion = $trashPage.items[0].version })
$afterRestore = LoadPage $viewer
Assert ($afterRestore.total -eq 2 -and $restore.version -eq ($trash.version + 1)) "restore media"

Assert ((Request POST "/api/v1/auth/logout" $editor).StatusCode -eq 200) "logout response"
$afterLogout = Request GET "/api/v1/media" $editor
Assert ($afterLogout.StatusCode -eq 401) "revoked token"
$deactivate = Json (Request PATCH "/api/v1/users/$($viewerAccount.id)/active" $admin @{ active = $false })
$inactiveLogin = Request POST "/api/v1/auth/login" @{} @{ username = "viewer-e2e"; password = $ViewerPassword }
$selfDeactivate = Request PATCH "/api/v1/users/$($adminLogin.user.id)/active" $admin @{ active = $false }
Assert (-not $deactivate.active -and $inactiveLogin.StatusCode -eq 401) "inactive account"
Assert ($selfDeactivate.StatusCode -eq 400) "self deactivation blocked"

$audit = Json (Request GET "/api/v1/audit?limit=100" $admin)
$actions = @($audit | ForEach-Object action)
foreach ($required in @("library.root.import", "media.favorite.set", "media.edit.create", "media.trash", "media.restore", "user.create", "user.role.update", "user.active.update")) {
  Assert ($actions -contains $required) "audit action $required"
}

[pscustomobject]@{
  health = $health.status
  indexed = $import.indexedCount
  videoThumbnailBytes = $videoThumb.RawContentLength
  rangeStatus = $range.StatusCode
  incrementalAdd = $true
  incrementalModifyVersion = "$oldIncrementalVersion->$($modified.version)"
  incrementalDelete = $deleted
  viewerWriteStatus = $viewerWrite.StatusCode
  staleWriteStatus = $stale.StatusCode
  editRevision = $edit.revision
  originalHashPreserved = ($hashBefore -eq $hashAfter)
  visibleAfterTrash = $afterTrash.total
  recoverableTrashItems = $trashPage.total
  visibleAfterRestore = $afterRestore.total
  loggedOutTokenStatus = $afterLogout.StatusCode
  inactiveLoginStatus = $inactiveLogin.StatusCode
  auditActionCount = ($actions | Sort-Object -Unique).Count
} | ConvertTo-Json -Compress
