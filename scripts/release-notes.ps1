#requires -Version 5.1
<#
.SYNOPSIS
    Generates normalized Markdown release notes from Conventional Commit messages.

.DESCRIPTION
    Reads the non-merge commits reachable from -Tag (or HEAD when the tag is not
    present locally) since the previous v* tag and groups them by Conventional
    Commit type.  The output is UTF-8 (no BOM) Markdown and is used as the GitHub
    Release body by .github/workflows/build-release.yml.

    Commit subject format:

        <type>(<scope>)!: <summary>

    - type: feat, fix, perf, refactor, docs, build, ci, test, style, chore, revert
    - scope (optional): plugin, hooks, font, translations, updater, config, log,
      build, release, docs, deps, ...
    - "!" and/or a "BREAKING CHANGE: ..." footer mark a breaking change.

    Body lines that start with "- " or "* " are included as sub-bullets under the
    commit's release-note entry.  Commit subjects that do not follow the format
    are still included under "其他变更"; nothing is silently dropped.  The
    generated Markdown headings and labels are Chinese; commit type tokens and
    optional scopes remain English identifiers.

.PARAMETER Version
    Version shown in the release-note title, for example 1.1.0.

.PARAMETER Tag
    Tag being released, for example v1.1.0.  Defaults to "v$Version".  When the
    tag does not exist in the local clone, HEAD is used so the script can be
    previewed before tagging.

.PARAMETER OutputPath
    Markdown output file.  Relative paths resolve against the repository root.
    Defaults to release-notes.md.

.EXAMPLE
    pwsh -File scripts\release-notes.ps1 -Version 1.1.0 -Tag v1.1.0
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$Version,

    [string]$Tag = '',

    [string]$OutputPath = 'release-notes.md'
)

$ErrorActionPreference = 'Stop'

try {
    [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
    $OutputEncoding = [System.Text.UTF8Encoding]::new($false)
}
catch {
    # Non-console hosts (e.g. some CI runners) may not allow changing the
    # console encoding; Git output is still decoded as UTF-8 by PowerShell 7.
}

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$RepoSlug = 'XCLHove/RBRi18n-rust'
$RepoUrl = "https://github.com/$RepoSlug"

function Invoke-Git {
    param(
        [Parameter(Mandatory = $true)]
        [string[]]$GitArgs,

        [switch]$AllowFailure
    )

    # Windows PowerShell 5.1 turns native stderr into a terminating error when
    # $ErrorActionPreference is Stop, even with 2>&1 and -AllowFailure.  Keep
    # the preference at Continue for the native call and decide by exit code.
    $previousErrorAction = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $output = & git -C $ProjectRoot -c i18n.logOutputEncoding=UTF-8 @GitArgs 2>&1
        $exitCode = $LASTEXITCODE
    }
    finally {
        $ErrorActionPreference = $previousErrorAction
    }
    if ($exitCode -ne 0 -and -not $AllowFailure) {
        $detail = ($output | Out-String).Trim()
        throw "git $($GitArgs -join ' ') failed (exit $exitCode): $detail"
    }
    return [pscustomobject]@{
        ExitCode = $exitCode
        Output = @($output)
    }
}

function ConvertTo-MarkdownText {
    param([AllowNull()][string]$Text)

    if ($null -eq $Text) {
        return ''
    }
    # Commit text is data, not Markdown.  HTML-escape angle brackets/ampersands
    # and backslash-escape inline Markdown punctuation so subjects such as
    # "<tag>" or "*important*" stay visible literally in the release body.
    $safe = $Text.Replace('&', '&amp;').Replace('<', '&lt;').Replace('>', '&gt;')
    foreach ($character in @('\', '`', '*', '_', '[', ']')) {
        $safe = $safe.Replace($character, '\' + $character)
    }
    return $safe
}

function Add-ReleaseSection {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Title,

        [object[]]$Items = @(),

        [System.Collections.Generic.List[string]]$Lines
    )

    if ($Items.Count -eq 0) {
        return
    }
    $Lines.Add("## $Title")
    $Lines.Add('')
    foreach ($item in $Items) {
        $prefix = if ($item.Scope) { "**$(ConvertTo-MarkdownText $item.Scope):** " } else { '' }
        $description = ConvertTo-MarkdownText $item.Description
        $Lines.Add("- $prefix$description ([$($item.ShortHash)]($RepoUrl/commit/$($item.Hash)))")
        foreach ($bullet in $item.Bullets) {
            $Lines.Add("  - $(ConvertTo-MarkdownText $bullet)")
        }
        if ($item.BreakingNote) {
            $Lines.Add("  - **破坏性变更**：$(ConvertTo-MarkdownText $item.BreakingNote)")
        }
    }
    $Lines.Add('')
}

# --- Resolve the tag and the previous release tag -----------------------------

$tagRef = if ([string]::IsNullOrWhiteSpace($Tag)) { "v$Version" } else { $Tag.Trim() }
$tagCheck = Invoke-Git -GitArgs @('rev-parse', '-q', '--verify', "refs/tags/$tagRef") -AllowFailure
$hasTag = $tagCheck.ExitCode -eq 0
$toRef = if ($hasTag) { $tagRef } else { 'HEAD' }

$previousTag = $null
$parentCheck = Invoke-Git -GitArgs @('rev-parse', '-q', '--verify', "$toRef^") -AllowFailure
if ($parentCheck.ExitCode -eq 0) {
    $previousResult = Invoke-Git -GitArgs @('describe', '--tags', '--abbrev=0', '--match', 'v*', "$toRef^") -AllowFailure
    if ($previousResult.ExitCode -eq 0 -and $previousResult.Output.Count -gt 0) {
        $candidate = ($previousResult.Output -join "`n").Trim()
        if ($candidate -and $candidate -ne $tagRef) {
            $previousTag = $candidate
        }
    }
}

$range = if ($previousTag) { "$previousTag..$toRef" } else { $toRef }

# --- Read commits -------------------------------------------------------------

$format = '%H%x1f%h%x1f%s%x1f%b%x1e'
$logResult = Invoke-Git -GitArgs @('log', '--no-merges', "--pretty=format:$format", $range)
$raw = ($logResult.Output -join "`n")

$typeTitles = @{
    'feat'     = '新功能'
    'fix'      = '问题修复'
    'perf'     = '性能优化'
    'refactor' = '重构'
    'docs'     = '文档'
    'build'    = '构建'
    'ci'       = 'CI/CD'
    'test'     = '测试'
    'style'    = '样式'
    'chore'    = '维护'
    'revert'   = '回滚'
}
$sectionOrder = @(
    '新功能',
    '问题修复',
    '性能优化',
    '重构',
    '文档',
    '构建',
    'CI/CD',
    '测试',
    '样式',
    '维护',
    '回滚',
    '其他变更'
)
$subjectPattern = '^(?<type>[A-Za-z]+)(?:\((?<scope>[^)]+)\))?(?<breaking>!)?:\s+(?<description>.+)$'

$entries = New-Object System.Collections.Generic.List[object]
foreach ($record in ($raw -split "\x1e")) {
    $record = $record.Trim()
    if ([string]::IsNullOrEmpty($record)) {
        continue
    }
    $parts = $record -split "\x1f", 4
    if ($parts.Count -lt 3) {
        continue
    }

    $fullHash = $parts[0].Trim()
    $shortHash = $parts[1].Trim()
    $subject = $parts[2].Trim()
    $body = if ($parts.Count -ge 4) { $parts[3] } else { '' }
    $body = $body -replace "`r`n", "`n"
    $body = $body -replace "`r", "`n"

    $section = '其他变更'
    $scope = ''
    $description = $subject
    $breaking = $false
    $subjectMatched = $false

    if ($subject -match $subjectPattern) {
        $type = $Matches['type'].ToLowerInvariant()
        if ($typeTitles.ContainsKey($type)) {
            $subjectMatched = $true
            $section = $typeTitles[$type]
            if ($Matches['scope']) {
                $scope = $Matches['scope'].Trim()
            }
            $description = $Matches['description'].Trim()
            $breaking = ($Matches['breaking'] -eq '!')
        }
    }

    $bullets = New-Object System.Collections.Generic.List[string]
    foreach ($line in ($body -split "`n")) {
        if ($line -match '^\s*[-*]\s+(.+)$') {
            $bullet = $Matches[1].Trim()
            if ($bullet -and $bullet -notmatch '^(BREAKING(?: |-)CHANGE|Signed-off-by|Co-authored-by):') {
                $bullets.Add($bullet)
            }
        }
    }

    $breakingNote = $null
    foreach ($line in ($body -split "`n")) {
        if ($line -match '^\s*BREAKING(?: |-)CHANGE:\s*(.+)$') {
            $breakingNote = $Matches[1].Trim()
            break
        }
    }
    if ($breakingNote) {
        $breaking = $true
    }

    if (-not $description) {
        continue
    }

    $entries.Add([pscustomobject]@{
        Section     = $section
        Scope       = $scope
        Description = $description
        Hash        = $fullHash
        ShortHash   = $shortHash
        Bullets     = @($bullets)
        Breaking    = $breaking
        BreakingNote = if ($breakingNote) { $breakingNote } else { '' }
    })
}

if ($entries.Count -eq 0) {
    $entries.Add([pscustomobject]@{
        Section     = '其他变更'
        Scope       = ''
        Description = '未找到本次发布的提交'
        Hash        = $toRef
        ShortHash   = $toRef
        Bullets     = @()
        Breaking    = $false
        BreakingNote = ''
    })
}

# --- Render Markdown ----------------------------------------------------------

$dateResult = Invoke-Git -GitArgs @('log', '-1', '--format=%cs', $toRef) -AllowFailure
$releaseDate = if ($dateResult.ExitCode -eq 0 -and $dateResult.Output.Count -gt 0) {
    ($dateResult.Output -join "`n").Trim()
} else {
    ''
}
if (-not $releaseDate) {
    $releaseDate = (Get-Date).ToUniversalTime().ToString('yyyy-MM-dd')
}

$lines = New-Object System.Collections.Generic.List[string]
$lines.Add("# RBRi18n-rust v$Version")
$lines.Add('')
$lines.Add("发布日期：$releaseDate")
$lines.Add('')

$breakingEntries = @($entries | Where-Object { $_.Breaking })
Add-ReleaseSection -Title '破坏性变更' -Items $breakingEntries -Lines $lines

foreach ($section in $sectionOrder) {
    $items = @($entries | Where-Object { (-not $_.Breaking) -and ($_.Section -eq $section) })
    Add-ReleaseSection -Title $section -Items $items -Lines $lines
}

if ($previousTag) {
    $lines.Add("**完整变更记录**：$RepoUrl/compare/$previousTag...$toRef")
}
elseif ($hasTag) {
    $lines.Add("**完整变更记录**：$RepoUrl/commits/$tagRef")
}
else {
    $lines.Add("**完整变更记录**：$RepoUrl/commits")
}
$lines.Add('')

# --- Write output (UTF-8 without BOM, LF) -------------------------------------

if ([System.IO.Path]::IsPathRooted($OutputPath)) {
    $resolvedOutput = [System.IO.Path]::GetFullPath($OutputPath)
}
else {
    $resolvedOutput = [System.IO.Path]::GetFullPath((Join-Path $ProjectRoot $OutputPath))
}
$outputDir = Split-Path -Parent $resolvedOutput
if ($outputDir -and -not (Test-Path -LiteralPath $outputDir -PathType Container)) {
    New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
}

$content = (($lines -join "`n").TrimEnd()) + "`n"
[System.IO.File]::WriteAllText($resolvedOutput, $content, [System.Text.UTF8Encoding]::new($false))

$previousDisplay = if ($previousTag) { $previousTag } else { 'none' }
Write-Host "Release notes: $resolvedOutput"
Write-Host "  Version       : $Version"
Write-Host "  Tag           : $tagRef (present: $hasTag)"
Write-Host "  Previous tag  : $previousDisplay"
Write-Host "  Commits       : $($entries.Count)"
Write-Host "  Range         : $range"
