param([Parameter(Mandatory = $true)][string]$Directory, [switch]$WindowOnly)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $Directory).ProviderPath
$cli = Join-Path $root 'mcfx.exe'
$studio = Join-Path $root 'mcfx-studio.exe'
if (!$WindowOnly) {
$releaseVersion = '0.93.0'
$skim93Samples = @('skim93','touch93','tap93','pair93','chime93','yz93_a','yz93_b','yz93_c')
$wing92Samples = @('wing92','split92','arc92','fork92','join92','sy92_a','sy92_b','sy92_c')
$swallow91Samples = @('swal91','pass91','yield91','ring91','meet91','gy91_a','gy91_b','gy91_c')
$flock90Samples = @('flock90','solo90','boat90','line90','gust90','hc90_a','hc90_b','hc90_c')
$bloom89Samples = @('bloom89','bud89','light89','open89','wave89','pf89_a','pf89_b','pf89_c')
$brushSamples = @('dian69','bai69','koi_a','koi_b','koi_c','red69','tri69','mist69','moon69')
$puff88Samples = @('puff88','tuft88','ink88','lamp88','bend88','hl88_a','hl88_b','hl88_c')
$hall87Samples = @('hall87','gust87','air87','fade87','relay87','chm87_a','chm87_b','chm87_c')
$bell86Samples = @('bell86','tone86','drive86','tempo86','share86','shw86_a','shw86_b','shw86_c')
$rain85Samples = @('rain85','drop85','chime85','trio85','pace85','dew85_a','dew85_b','dew85_c')
$pearlSamples = @('pearl84','skip84','tip84','three84','heft84','win84_a','win84_b','win84_c')
$skiffSamples = @('skiff83','dip83','join83','flap83','pond83','fly83_a','fly83_b','fly83_c')
$ferrySamples = @('ferry82','mote82','glow82','warm82','touch82','den82_a','den82_b','den82_c')
$lampSamples = @('lamp81','wick81','pool81','hues81','gaze81','qiu81_a','qiu81_b','qiu81_c')
$autumnSamples = @('maple80','red80','link80','vein80','relay80','ju80_a','ju80_b','ju80_c')
$frostSamples = @('frost79','petal79','pin79','touch79','tint79','lu79_a','lu79_b','lu79_c')
$snowSamples = @('snow78','ear78','sync78','wave78','shed78','zhu78_a','zhu78_b','zhu78_c')
$reedSamples = @('reed77','sprig77','bend77','trio77','drift77','liu77_a','liu77_b','liu77_c')
$willowSamples = @('willow','twig76','slow76','turn76','lend76','liu_a','liu_b','liu_c')
$kiteSamples = @('kite75','silk75','line75','pair75','blank75','fin_a','fin_b','fin_c')
$leapSamples = @('yue74','yi74','line74','dash74','share74','fish_a','fish_b','fish_c')
$edgeSamples = @('hui73','hua73','thin73','tip73','loan73','edge_a','edge_b','edge_c')
$swiftSamples = @('yan72','lue72','dash72','flick72','pace72','swift_a','swift_b','swift_c')
$cloudSamples = @('xing71','lv71','lan_a','lan_b','lan_c','join71','gap71','edge71','rush_b','rush_c')
$penSamples = @('lan70','ye70','dian_a','dian_b','dian_c','line70','press70','light70')
$inkSamples = @('koi68','solo68','flow_a','flow_b','flow_c','ember68','trace68','cross68')
$streamSamples = @('flow67','pass67','deng_a','deng_b','deng_c','line67','queue67','meet67')
$lanternSamples = @('deng66','dual66','bin_a','bin_b','bin_c','bank66','ring66','depth66')
$bindiSamples = @('bin65','duo65','hua_a','hua_b','hua_c','late65','pair65','space65')
$blossomSamples = @('hua64','chu64','lot_a','lot_b','lot_c','ripple6','star64','petal64')
$lotusSamples = @('slian','yiban','pour_a','pour_b','pour_c','ring63','mark63','silk63')
$bambooSamples = @('tingzhu','yiqing','slip_a','slip_b','slip_c','edge62','spin62','flow62')
$eavesSamples = @('yanyu','yudi','pond_a','pond_b','pond_c','wall61','slip61','leaf61')
$contactSamples = @('dianbo','yidi','xy_a','xy_b','xy_c','spark60','rain60','veil60')
$previousSamples = @('xianyue','yuebai','mz_a','mz_b','mingzhu','lamp59','stars59','bird59','ring', 'orbit', 'nova', 'wisp', 'arc', 'sigil', 'crystal', 'bloom', 'glyph', 'orrery', 'burst', 'rise', 'abyss', 'fall', 'dial', 'plume', 'facet', 'huifeng', 'breeze', 'orbs', 'orbs_a', 'orbs_b', 'wind58', 'leaf58', 'pull58', 'yuyu', 'shuyu', 'beads', 'beads_a', 'beads_b', 'pop57', 'ember57', 'edge57', 'luoyu', 'yiling', 'tuzhu', 'tuzhu_a', 'tuzhu_b', 'liuyu', 'yihen', 'orb', 'orb_a', 'orb_b', 'luan', 'suling', 'whelp', 'whelp_a', 'whelp_b', 'crane', 'egret', 'glanceb', 'glance', 'coil', 'warning', 'petal', 'petal_s', 'wing', 'airwing', 'flora', 'glow', 'glint', 'pollen', 'fan', 'silk', 'halo', 'gilt', 'fleck', 'scales', 'firefly', 'ember', 'stars', 'river', 'reed', 'home', 'drift')
foreach ($name in ($skim93Samples + $wing92Samples + $swallow91Samples + $flock90Samples + $bloom89Samples + $puff88Samples + $hall87Samples + $bell86Samples + $rain85Samples + $pearlSamples + $skiffSamples + $ferrySamples + $lampSamples + $autumnSamples + $frostSamples + $snowSamples + $reedSamples + $willowSamples + $kiteSamples + $leapSamples + $edgeSamples + $swiftSamples + $cloudSamples + $penSamples + $brushSamples + $inkSamples + $streamSamples + $lanternSamples + $bindiSamples + $blossomSamples + $lotusSamples + $bambooSamples + $eavesSamples + $contactSamples + $previousSamples)) {
    $source = Join-Path $root "examples\$name.mcfx.json"
    & $cli frame $source 0 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Cannot read $source" }
    Write-Output "$name loaded"
}

# Exercise every tick with the Windows compiler, including the two controls.
$plumeCosts = @{
    skim93 = @(45,9138,488)
    touch93 = @(12,2016,114)
    tap93 = @(12,948,54)
    pair93 = @(12,948,54)
    chime93 = @(12,948,54)
    yz93_a = @(45,9138,488)
    yz93_b = @(45,9138,488)
    yz93_c = @(45,9138,488)
    wing92 = @(45,9138,488)
    split92 = @(12,2016,114)
    arc92 = @(12,948,54)
    fork92 = @(12,948,54)
    join92 = @(12,948,54)
    sy92_a = @(32,8624,488)
    sy92_b = @(32,8624,488)
    sy92_c = @(32,8624,488)
    swal91 = @(32,8624,488)
    pass91 = @(12,2016,114)
    yield91 = @(12,948,54)
    ring91 = @(12,948,54)
    meet91 = @(12,948,54)
    gy91_a = @(45,9138,488)
    gy91_b = @(45,9138,488)
    gy91_c = @(45,9138,488)
    flock90 = @(45,9138,488)
    solo90 = @(12,2022,114)
    boat90 = @(12,948,54)
    line90 = @(12,948,54)
    gust90 = @(12,948,54)
    hc90_a = @(45,9138,488)
    hc90_b = @(45,9138,488)
    hc90_c = @(45,9138,488)
    bloom89 = @(45,9138,488)
    bud89 = @(12,2022,114)
    light89 = @(12,948,54)
    open89 = @(12,948,54)
    wave89 = @(12,948,54)
    pf89_a = @(45,9138,488)
    pf89_b = @(45,9138,488)
    pf89_c = @(45,9138,488)
    puff88 = @(45,9138,488)
    tuft88 = @(12,2022,114)
    ink88 = @(12,948,54)
    lamp88 = @(12,948,54)
    bend88 = @(12,948,54)
    hl88_a = @(45,9138,488)
    hl88_b = @(45,9138,488)
    hl88_c = @(45,9138,488)
    hall87 = @(45,9138,488)
    gust87 = @(12,2022,114)
    air87 = @(12,948,54)
    fade87 = @(12,948,54)
    relay87 = @(12,948,54)
    chm87_a = @(45,9138,488)
    chm87_b = @(45,9138,488)
    chm87_c = @(45,9138,488)
    bell86 = @(45,9138,488)
    tone86 = @(12,2022,114)
    drive86 = @(12,948,54)
    tempo86 = @(12,948,54)
    share86 = @(12,948,54)
    shw86_a = @(45,9138,488)
    shw86_b = @(45,9138,488)
    shw86_c = @(45,9138,488)
    rain85 = @(45,9138,488)
    drop85 = @(12,2022,114)
    chime85 = @(12,948,54)
    trio85 = @(12,948,54)
    pace85 = @(12,948,54)
    dew85_a = @(45,9138,488)
    dew85_b = @(45,9138,488)
    dew85_c = @(45,9138,488)
    pearl84 = @(45,9138,488)
    skip84 = @(12,2022,114)
    tip84 = @(12,948,54)
    three84 = @(12,948,54)
    heft84 = @(12,948,54)
    win84_a = @(45,9138,488)
    win84_b = @(45,9138,488)
    win84_c = @(45,9138,488)
    skiff83 = @(45,9138,488)
    dip83 = @(12,2022,114)
    join83 = @(12,948,54)
    flap83 = @(12,948,54)
    pond83 = @(12,948,54)
    fly83_a = @(45,9138,488)
    fly83_b = @(45,9138,488)
    fly83_c = @(45,9138,488)
    ferry82 = @(45,9138,488)
    mote82 = @(12,2022,114)
    glow82 = @(12,948,54)
    warm82 = @(12,948,54)
    touch82 = @(12,948,54)
    den82_a = @(45,9138,488)
    den82_b = @(45,9138,488)
    den82_c = @(45,9138,488)
    lamp81 = @(45,9138,488)
    wick81 = @(12,2022,114)
    pool81 = @(12,948,54)
    hues81 = @(12,948,54)
    gaze81 = @(12,948,54)
    qiu81_a = @(45,9138,488)
    qiu81_b = @(45,9138,488)
    qiu81_c = @(45,9138,488)
    maple80 = @(45,9138,488)
    red80 = @(12,2022,114)
    link80 = @(12,948,54)
    vein80 = @(12,948,54)
    relay80 = @(12,948,54)
    ju80_a = @(45,9138,488)
    ju80_b = @(45,9138,488)
    ju80_c = @(45,9138,488)
    frost79 = @(45,9138,488)
    petal79 = @(12,2022,114)
    pin79 = @(12,948,54)
    touch79 = @(12,948,54)
    tint79 = @(12,948,54)
    lu79_a = @(45,9138,488)
    lu79_b = @(45,9138,488)
    lu79_c = @(45,9138,488)
    snow78 = @(45,9138,488)
    ear78 = @(12,2022,114)
    sync78 = @(12,948,54)
    wave78 = @(12,948,54)
    shed78 = @(12,948,54)
    zhu78_a = @(45,9138,488)
    zhu78_b = @(45,9138,488)
    zhu78_c = @(45,9138,488)
    reed77 = @(45,9138,488)
    sprig77 = @(12,2022,114)
    bend77 = @(12,948,54)
    trio77 = @(12,948,54)
    drift77 = @(12,948,54)
    liu77_a = @(45,9138,488)
    liu77_b = @(45,9138,488)
    liu77_c = @(45,9138,488)
    willow = @(45,9138,488)
    twig76 = @(12,2022,114)
    slow76 = @(12,948,54)
    turn76 = @(12,948,54)
    lend76 = @(12,948,54)
    liu_a = @(42,4546,248)
    liu_b = @(42,4546,248)
    liu_c = @(42,4546,248)
    kite75 = @(45,9138,488)
    silk75 = @(12,2022,114)
    line75 = @(12,948,54)
    pair75 = @(12,948,54)
    blank75 = @(12,948,54)
    fin_a = @(42,4546,248)
    fin_b = @(42,4546,248)
    fin_c = @(42,4546,248)
    yue74 = @(51,9138,488)
    yi74 = @(12,2022,114)
    line74 = @(12,948,54)
    dash74 = @(12,948,54)
    share74 = @(12,948,54)
    fish_a = @(42,4546,248)
    fish_b = @(42,4546,248)
    fish_c = @(42,4546,248)
    hui73 = @(51,11109)
    hua73 = @(15,2025)
    thin73 = @(12,948)
    tip73 = @(10,1180)
    loan73 = @(6,708)
    edge_a = @(42,4546)
    edge_b = @(42,4546)
    edge_c = @(42,4546)
    yan72 = @(51,11109)
    lue72 = @(15,2581)
    dash72 = @(12,881)
    flick72 = @(12,1313)
    pace72 = @(5,546)
    swift_a = @(42,4546)
    swift_b = @(42,4546)
    swift_c = @(42,4546)
    xing71 = @(57,11213)
    lv71 = @(19,2470)
    lan_a = @(57,10924)
    lan_b = @(57,10924)
    lan_c = @(57,10924)
    join71 = @(24,2832)
    gap71 = @(20,2360)
    edge71 = @(23,1901)
    rush_b = @(42,4546)
    rush_c = @(42,4546)
    lan70 = @(57,10924)
    ye70 = @(17,2283)
    dian_a = @(42,4669)
    dian_b = @(42,4958)
    dian_c = @(42,4546)
    line70 = @(24,2832)
    press70 = @(24,2832)
    light70 = @(23,1901)
    dian69 = @(42,4669)
    bai69 = @(28,3307)
    koi_a = @(43,8279)
    koi_b = @(43,8858)
    koi_c = @(43,7881)
    red69 = @(7,1561)
    tri69 = @(27,2025)
    mist69 = @(21,944)
    moon69 = @(90,11000)
    koi68 = @(43,8279)
    solo68 = @(40,4405)
    flow_a = @(90,11359)
    flow_b = @(90,11115)
    flow_c = @(90,10997)
    ember68 = @(7,748)
    trace68 = @(7,1271)
    cross68 = @(14,2881)
    flow67 = @(90,11359)
    pass67 = @(80,8959)
    deng_a = @(90,11376)
    deng_b = @(90,11376)
    deng_c = @(90,11376)
    line67 = @(90,11359)
    queue67 = @(90,11359)
    meet67 = @(80,8959)
    deng66 = @(90,11376)
    dual66 = @(80,8975)
    bin_a = @(90,13771)
    bin_b = @(90,13771)
    bin_c = @(90,13771)
    bank66 = @(90,11473)
    ring66 = @(90,11431)
    depth66 = @(90,8219)
    bin65 = @(90,13771)
    duo65 = @(90,8219)
    hua_a = @(90,13796)
    hua_b = @(90,13687)
    hua_c = @(90,13636)
    late65 = @(90,13769)
    pair65 = @(90,13780)
    space65 = @(90,13561)
    hua64 = @(90,13796)
    chu64 = @(22,1615)
    lot_a = @(90,13785)
    lot_b = @(90,13744)
    lot_c = @(90,13799)
    ripple6 = @(15,728)
    star64 = @(39,3071)
    petal64 = @(12,764)
    slian = @(90,13785)
    yiban = @(25,1667)
    pour_a = @(25,3055)
    pour_b = @(25,3055)
    pour_c = @(25,2581)
    ring63 = @(19,1192)
    mark63 = @(39,3087)
    silk63 = @(36,2550)
    tingzhu = @(90,13998)
    yiqing = @(25,3055)
    slip_a = @(36,2866)
    slip_b = @(36,2866)
    slip_c = @(36,2890)
    edge62 = @(36,2436)
    spin62 = @(39,3123)
    flow62 = @(42,2770)
    yanyu = @(90,14027)
    yudi = @(25,3219)
    pond_a = @(37,3831)
    pond_b = @(35,3894)
    pond_c = @(37,3944)
    wall61 = @(39,3156)
    slip61 = @(36,2866)
    leaf61 = @(42,3108)
    dianbo = @(90,14080)
    yidi = @(23,3289)
    xy_a = @(91,14450)
    xy_b = @(91,14450)
    xy_c = @(90,14100)
    spark60 = @(29,2336)
    rain60 = @(37,3831)
    veil60 = @(53,8132)
    xianyue = @(91,14450)
    yuebai = @(24,3666)
    mz_a = @(97,18606)
    mz_b = @(97,18606)
    mingzhu = @(97,18534)
    lamp59 = @(20,3667)
    stars59 = @(18,3312)
    bird59 = @(31,5258)
    huifeng = @(91,18418)
    breeze = @(26,5846)
    orbs = @(97,18606)
    orbs_a = @(97,18719)
    orbs_b = @(97,18664)
    wind58 = @(19,2424)
    leaf58 = @(20,3040)
    pull58 = @(22,3026)
    yuyu = @(91,18423)
    shuyu = @(26,5846)
    beads_a = @(97,18229)
    beads_b = @(97,25220)
    beads = @(97,18719)
    pop57 = @(32,653)
    ember57 = @(19,2424)
    edge57 = @(26,1381)
    luoyu = @(91,18167)
    yiling = @(26,5737)
    tuzhu_a = @(97,18017)
    tuzhu_b = @(97,25220)
    tuzhu = @(97,18229)
    liuyu = @(91,17526)
    yihen = @(26,5760)
    orb_a = @(97,25220)
    orb_b = @(97,25220)
    orb   = @(97,18017)
}
foreach ($name in $plumeCosts.Keys) {
    $cost = & $cli analyze (Join-Path $root "examples\$name.mcfx.json") | ConvertFrom-Json
    $segmented = ($skim93Samples -contains $name) -or ($wing92Samples -contains $name) -or ($swallow91Samples -contains $name) -or ($flock90Samples -contains $name) -or ($bloom89Samples -contains $name) -or ($puff88Samples -contains $name) -or ($hall87Samples -contains $name) -or ($bell86Samples -contains $name) -or ($rain85Samples -contains $name) -or ($pearlSamples -contains $name) -or ($skiffSamples -contains $name) -or ($ferrySamples -contains $name) -or ($willowSamples -contains $name) -or ($reedSamples[0,1,5,6,7] -contains $name) -or ($snowSamples[0,1,5,6,7] -contains $name) -or ($frostSamples[0,1,5,6,7] -contains $name) -or ($autumnSamples[0,1,5,6,7] -contains $name) -or ($lampSamples[0,1,5,6,7] -contains $name)
    $continuity = $segmented -or ($lampSamples -contains $name) -or ($autumnSamples -contains $name) -or ($frostSamples -contains $name) -or ($snowSamples -contains $name) -or ($reedSamples -contains $name) -or ($kiteSamples -contains $name)
    if (($edgeSamples -contains $name) -or ($leapSamples -contains $name) -or $continuity) {
        if ($LASTEXITCODE -ne 0) { throw "Analyze failed: $name" }
        $range = & $cli lifetime (Join-Path $root "examples\$name.mcfx.json") | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $range.confidence_percent -ne 90 -or
            $range.expected -ne $cost.before.peak_expected_demand -or
            $range.lower -gt $range.expected -or $range.expected -gt $range.upper -or
            $range.reserve -ne ($range.upper - $range.expected) -or $range.stress -lt $range.upper) {
            throw "Invalid lifetime forecast: $name"
        }
    }
    $expected = $plumeCosts[$name]
    $peakMismatch = $cost.single.peak_sites -ne $expected[0]
    if (($leapSamples -contains $name) -or $continuity) {
        # A conserved total may move from a crowded tick to a quieter one.
        if (($kiteSamples -notcontains $name) -and ($reedSamples -notcontains $name) -and ($snowSamples -notcontains $name) -and ($frostSamples -notcontains $name) -and ($autumnSamples -notcontains $name) -and ($lampSamples -notcontains $name) -and ($ferrySamples -notcontains $name) -and ($skiffSamples -notcontains $name) -and ($pearlSamples -notcontains $name) -and ($bell86Samples -notcontains $name) -and ($hall87Samples -notcontains $name) -and ($puff88Samples -notcontains $name) -and ($skim93Samples -notcontains $name) -and ($wing92Samples -notcontains $name) -and ($swallow91Samples -notcontains $name) -and ($flock90Samples -notcontains $name) -and ($bloom89Samples -notcontains $name)) { $peakMismatch = $cost.single.peak_sites -gt $expected[0] }
        if ((($autumnSamples + $lampSamples + $ferrySamples + $skiffSamples + $pearlSamples + $rain85Samples + $bell86Samples + $hall87Samples + $puff88Samples + $bloom89Samples + $flock90Samples + $swallow91Samples + $wing92Samples + $skim93Samples) -contains $name) -and ($range.upper -gt $expected[2])) { throw "Lifetime upper exceeds cap: $name" }
        if ($range.expected -gt $expected[2]) { throw "Lifetime cap exceeded: $name" }
        # Native stdout is UTF-8. Windows PowerShell's OEM code page can
        # consume the closing quote after a Chinese diagnostic in a JSON string.
        $savedEncoding = [Console]::OutputEncoding
        try {
            [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
            $cadence = & $cli cadence (Join-Path $root "examples\$name.mcfx.json") | ConvertFrom-Json
        } finally {
            [Console]::OutputEncoding = $savedEncoding
        }
        if ($LASTEXITCODE -ne 0 -or $cadence.warning -or $cadence.before.total -ne $expected[1] -or
            $cadence.after.total -ne $expected[1] -or $cadence.after.peak -ne $cost.single.peak_sites -or
            $cadence.after.alive -gt $cadence.alive_limit) {
            throw "Screen budget mismatch: $name"
        }
        if ((($bloom89Samples + $flock90Samples + $swallow91Samples + $wing92Samples + $skim93Samples) -contains $name) -and ($cadence.before.peak -ne $expected[0] -or
            $cadence.alive_limit -ne $expected[2] -or $cadence.after.alive -ne $range.expected)) {
            throw "Component lifetime or baseline budget mismatch: $name"
        }
        $screens = @($cadence.layers | Where-Object { $null -ne $_.screen })
        if ($name -eq 'fish_a') {
            if ($screens.Count -ne 0) { throw 'Reference tail must keep the 0.73 cadence' }
        } else {
            $sampleDoc = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root "examples\$name.mcfx.json") | ConvertFrom-Json
            $selected = @($sampleDoc.emitters | Where-Object { $null -ne $_.cadence.screen })
            # Cadence reports expanded layers. Adopted siblings already have
            # source rows, while generated copies add a prefixed row per layer.
            $projectedIds = @($selected | ForEach-Object { $_.id })
            foreach ($component in $sampleDoc.components) {
                foreach ($copy in $component.instances) {
                    if ($null -ne $copy.adopt -or $copy.enabled -eq $false) { continue }
                    foreach ($layer in $selected) {
                        if ($component.layers -contains $layer.id) {
                            $projectedIds += "$($copy.id)_$($layer.id)"
                        }
                    }
                }
            }
            if ($screens.Count -eq 0 -or $screens.Count -ne $projectedIds.Count -or
                (($screens.id | Sort-Object) -join ',') -cne (($projectedIds | Sort-Object) -join ',')) {
                throw "Projected layers differ for $name. Expected $projectedIds, got $($screens.id)"
            }
            $received = 0
            $donated = 0
            foreach ($layer in $screens) {
                if ($layer.screen.frames.Count -ne $sampleDoc.timeline.duration_ticks -or
                    !($layer.screen.frames | Where-Object { $_.active } | Select-Object -First 1)) {
                    throw "Missing visible frame for $name / $($layer.id)"
                }
                if ($continuity) {
                    $active = $layer.screen.frames | Where-Object { $_.active } | Select-Object -First 1
                    if ($null -eq $active.original_px -or $null -eq $active.longest_px -or
                        $null -eq $active.missing_ticks -or $null -eq $active.vanished) {
                        throw "Missing continuity diagnostics: $name / $($layer.id)"
                    }
                    if ($segmented) {
                        $phases = @($layer.screen.phases)
                        if ($layer.screen.warning -or ($name -ne 'liu_a' -and $phases.Count -eq 0)) {
                            throw "Missing segment diagnostics: $name / $($layer.id)"
                        }
                        if ($name -eq 'lend76' -and $layer.id -eq 'echo') {
                            $held = @($phases | Where-Object { $_.policy -eq 'hold' })
                            if ($held.Count -ne 2 -or $layer.screen.donated -eq 0) { throw 'No controlled lending on echo' }
                            foreach ($tick in ((0..77) + (141..239))) {
                                $frame = $layer.frames[$tick]
                                if ($frame.after -lt $frame.before) { throw "Echo lent during hold at tick $tick" }
                            }
                        }
                    }
                    if (($name -like 'fin_*' -or $name -like 'liu_*') -and $layer.id -eq 'tail_high') {
                        $turn = $layer.screen.frames[250]
                        $end = $layer.screen.frames[258]
                        if (!$turn.active -or !$end.active -or
                            ($name -eq 'fin_a' -and (!$turn.vanished -or $turn.longest_px -lt 200)) -or
                            ($name -ne 'fin_a' -and ($turn.vanished -or $turn.longest_px -gt 120 -or $end.vanished -or $end.longest_px -gt 121))) {
                            throw "Lost rapid-tail checkpoints: $name"
                        }
                    }
                }
                $received += $layer.screen.received
                $donated += $layer.screen.donated
            }
            if ($received -ne $donated -or ($name -eq 'share74' -and $received -eq 0)) {
                throw "Screen sharing mismatch: $name"
            }
        }
    }
    if ($LASTEXITCODE -ne 0 -or $peakMismatch -or
        $cost.single.particle_commands -ne $expected[1] -or $cost.single.requested_particles -ne $expected[1]) {
        throw "Particle budget mismatch: $name"
    }
}
Write-Output "Verified all $($plumeCosts.Count) particle budgets"
# Identical counts do not catch a different launch position or rotation.
# Compare every file of each new capture against a native Windows compilation.
Add-Type -AssemblyName System.IO.Compression.FileSystem
$checkedSamples = $skim93Samples + $wing92Samples + $swallow91Samples + $flock90Samples + $bloom89Samples + $puff88Samples + $hall87Samples + $bell86Samples + $rain85Samples + $pearlSamples + $skiffSamples + $ferrySamples + $lampSamples + $autumnSamples + $frostSamples + $snowSamples + $reedSamples + $willowSamples + $kiteSamples + $leapSamples + $edgeSamples + $swiftSamples + $cloudSamples + $penSamples + $brushSamples + $inkSamples + $streamSamples + $lanternSamples + $bindiSamples + $blossomSamples + $lotusSamples + $bambooSamples + $eavesSamples + $contactSamples + @('xianyue','yuebai','mz_a','mz_b','mingzhu','lamp59','stars59','bird59','huifeng','breeze','orbs','orbs_a','orbs_b','wind58','leaf58','pull58','yuyu','shuyu','beads_a','beads_b','beads','pop57','ember57','edge57')
foreach ($name in $checkedSamples) {
    $sample = Join-Path $root "samples\$name-1.21.8.zip"
    $source = Join-Path $root "examples\$name.mcfx.json"
    $scratch = Join-Path ([IO.Path]::GetTempPath()) ("mcfx-check-" + [guid]::NewGuid().ToString('N'))
    try {
        [IO.Compression.ZipFile]::ExtractToDirectory($sample, $scratch)
        if (($skim93Samples + $wing92Samples + $swallow91Samples + $flock90Samples) -contains $name) {
            $manifest = Get-Content -Encoding UTF8 -Raw -LiteralPath (Join-Path $scratch 'mcfx-manifest.json') | ConvertFrom-Json
            if ($manifest.id -cne $name -or $manifest.compiler_version -ne $releaseVersion -or
                $manifest.minecraft_version -ne '1.21.8' -or $manifest.duration_ticks -ne 320 -or
                $manifest.loop -ne $false -or $manifest.input_sha256 -ne (Get-FileHash -LiteralPath $source).Hash -or
                $manifest.stats.peak_sites -ne $plumeCosts[$name][0] -or
                $manifest.stats.particle_commands -ne $plumeCosts[$name][1]) {
                throw "Wrong release manifest: $name"
            }
            if ($name -eq 'yz93_c') {
                $captureManifest = $manifest
                $captureHash = (Get-FileHash -LiteralPath $sample).Hash.ToLowerInvariant()
            }
        }
        & $cli build $source --namespace "fx$name" --out $scratch --check | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Emission data differs on Windows: $name" }
    } finally {
        if ([IO.Directory]::Exists($scratch)) { [IO.Directory]::Delete($scratch, $true) }
    }
}
Write-Output "Verified every file of $($checkedSamples.Count) continuous emission, dynamics and contact packs"
# The JSON includes Chinese measurement notes. Read native stdout as UTF-8
# even on Windows PowerShell 5.1 and restore the caller's console afterwards.
$previousEncoding = [Console]::OutputEncoding
try {
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    $viewerProfile = Join-Path $root 'examples\profiles\viewers781.budget.json'
    $audience = & $cli audience (Join-Path $root 'examples\ear78.mcfx.json') '12,20,24,25' --budget $viewerProfile | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Bundled audience profile could not be read' }
    $defaults = & $cli audience (Join-Path $root 'examples\snow78.mcfx.json') '12,20,24,25' | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or $defaults.per_viewer.policy.culling.max_distance -ne 28 -or
        $defaults.reference.measured_split_policy.culling.max_distance -ne 24 -or
        ($defaults.per_viewer.matrix[0].viewers.packets -join ',') -ne '9138,6086,3471,3471') {
        throw 'The archived station layout must not override the project radius'
    }
} finally {
    [Console]::OutputEncoding = $previousEncoding
}
if (!$audience.current.policy.per_viewer -or $audience.reference.name -ne 'ear78' -or
    $audience.dispatch.checks_per_cycle -ne 4517 -or $audience.reference.measurements.Count -ne 12 -or
    ($audience.current.matrix.instances -join ',') -ne '1,4,8,16' -or
    ($audience.current.matrix[0].viewers.packets -join ',') -ne '2022,1428,929,0' -or
    $audience.current.matrix[3].packet_ceiling -ne 70064) {
    throw 'Portable four-viewer profile or runtime estimate differs from the measured example'
}
Write-Output 'Verified the bundled audience profile and four-viewer packet counts'
$profilePath = Join-Path $root 'examples\profiles\abyss.budget.json'
$case = & $cli analyze (Join-Path $root 'examples\abyss.mcfx.json') --budget $profilePath --instances 4 --spacing auto | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or $case.spacing -ne 40 -or $case.after.peak_sites -ne 1009) { throw 'Budget forecast mismatch' }
$scenePath = Join-Path $root 'examples\skyfall.scene.json'
$scene = & $cli scene $scenePath --distance 8 --auto | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or $scene.before.peak_sites -ne 2592 -or $scene.after.peak_sites -ne 1614 -or $scene.after.particle_commands -ne 113882 -or ($scene.starts -join ',') -ne '0,17,34,42,147,170') { throw 'Scene forecast mismatch' }
# The proposal contains UTF-8 scene and clip labels. Windows PowerShell
# otherwise decodes a native pipe with the current OEM code page.
$previousEncoding = [Console]::OutputEncoding
try {
    [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
    $twins = & $cli scene (Join-Path $root 'examples\twins.scene.json') --smart | ConvertFrom-Json
} finally {
    [Console]::OutputEncoding = $previousEncoding
}
if ($LASTEXITCODE -ne 0 -or $twins.plan.before.peak_sites -ne 5184 -or $twins.plan.staggered.peak_sites -ne 3096 -or $twins.plan.after.peak_sites -ne 2000 -or !$twins.plan.after.within_target -or ($twins.plan.observers.after.peak_sites -join ',') -ne '2000,1710,706,0') { throw 'Scene allocation or observer mismatch' }
Write-Output 'Smart budget and 4 observers verified'
$res = & $cli scene (Join-Path $root 'examples\resonance.scene.json') --namespace fxres --out (Join-Path $root 'samples\resonance-1.21.8.zip') --check | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or $res.after.peak_sites -ne 2025 -or $res.after.particle_commands -ne 154638 -or ($res.starts -join ',') -ne '0,0,13,13,29,26,42,42,147,147,170,170') { throw 'Resonance cue or quality mismatch' }
Write-Output 'Resonance and its standalone ZIP verified'
$astral = & $cli scene (Join-Path $root 'examples\astral.scene.json') --namespace fxastral --out (Join-Path $root 'samples\astral-1.21.8.zip') --check | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or $astral.after.peak_sites -ne 1236 -or $astral.after.particle_commands -ne 174274) { throw 'Automation bake mismatch' }
Write-Output 'Astral and its standalone ZIP verified'
foreach ($route in 'normal','long','break','manual') {
    $source = Join-Path $root 'examples\verdict.scene.json'
    $target = Join-Path $root "samples\verdict-$route-1.21.8.zip"
    $cast = & $cli scene $source --demo $route --namespace fxverdict --out $target --check | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or ($cast.runtime.demos.duration_ticks -join ',') -ne '240,540,142' -or ($cast.runtime.demos.particle_commands -join ',') -ne '150316,378271,73014') { throw "Runtime mismatch: $route" }
    if ($cast.runtime.demos[1].callbacks.pulse -ne 6 -or $cast.runtime.demos[2].callbacks.impact -or $cast.runtime.demos[2].callbacks.cancel -ne 1) {throw 'Incorrect verdict callbacks'}
    Write-Output "Verdict $route verified"
}
$peaks = @{full=4788;static=1222;dynamic=1636}
$previousEncoding = [Console]::OutputEncoding
try {
    [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
    foreach ($mode in 'full','static','dynamic') {
        $source = Join-Path $root 'examples\eclipse.battle.json'
        $target = Join-Path $root "samples\eclipse-$mode-1.21.8.zip"
        $battle = & $cli battle $source --mode $mode --namespace fxeclipse --out $target --check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $battle.peak_instances -ne 5 -or $battle.peak_sites -ne $peaks[$mode] -or $battle.callbacks.'sentinel/cancel' -ne 1 -or $battle.callbacks.'verdict/impact' -ne 1) { throw "Battle mismatch: $mode" }
        Write-Output "Eclipse $mode verified"
    }
    $simple = & $cli battle (Join-Path $root 'examples\landing.battle.json') --namespace fxlanding --out (Join-Path $root 'samples\landing-1.21.8.zip') --check | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or $simple.peak_sites -ne 40 -or $simple.particle_commands -ne 296 -or $simple.callbacks.'landing/hit' -ne 1) { throw 'Landing mismatch' }
    Write-Output 'Landing verified'
    foreach ($name in 'field16_before','field16','training','circle','sector','lane','spark','mend','dash','wave') {
        $path = "examples\practice\$name.battle.json"
        $ns = "fx$name"
        if ($name.StartsWith('field16')) { $path = "examples\$name.battle.json"; $ns = "fxfield" }
        if ($name -eq 'training') { $ns = 'fxtrain' }
        $target = Join-Path $root "samples\practice\$name-1.21.8.zip"
        $p = & $cli battle (Join-Path $root $path) --namespace $ns --out $target --check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $p.guard_failed) { throw "Practice mismatch: $name" }
        if ($name -eq 'field16_before') {
            if ($p.missed_frames -ne 38 -or $p.peak_sites -ne 100) { throw 'Lost unprotected baseline' }
        } elseif ($p.missed_frames -ne 0) { throw "Missing emissions: $name" }
        if ($name -eq 'field16' -and ($p.peak_sites -ne 96 -or $p.visibility.Count -ne 16 -or $p.callbacks.'landing/hit' -ne 16)) { throw 'Guarded ring mismatch' }
        if ($name -eq 'training' -and ($p.peak_instances -ne 7 -or $p.particle_commands -ne 1357)) { throw 'Mixed practice mismatch' }
    }
    Write-Output 'Verified all 10 practice packs'
    foreach ($name in 'bolt','sweep','thrust','link','aura','hunt') {
        $path = Join-Path $root "examples\hunt\$name.battle.json"
        $zip = Join-Path $root "samples\hunt\$name-1.21.8.zip"
        $p = & $cli battle $path --namespace "fx$name" --out $zip --check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $p.guard_failed -or !$p.battle.anchors) { throw "Anchored cast mismatch: $name" }
        if ($name -eq 'hunt' -and ($p.peak_instances -ne 10 -or $p.particle_commands -ne 3049)) { throw 'Hunt mismatch' }
    }
    Write-Output 'Verified all 6 Hunt packs'
    foreach ($name in 'arrow','seeker','ember','pierce','recall','ray','volley','range1','range4','range8','range16') {
        $path = Join-Path $root "examples\volley\$name.flight.json"
        $zip = Join-Path $root "samples\volley\$name-1.21.8.zip"
        $p = & $cli flight $path --namespace "fx$name" --out $zip --check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $p.dropped_sites -or !$p.battle.flight) { throw "Flight mismatch: $name" }
        if ($name -eq 'volley' -and ($p.events.hit -ne 7 -or $p.events.block -ne 2 -or $p.probes -ne 570 -or $p.particle_commands -ne 461)) { throw 'Volley mismatch' }
        if ($name -eq 'range16' -and ($p.launches -ne 640 -or $p.duration_ticks -ne 1200)) { throw 'Flight stress mismatch' }
    }
    Write-Output 'Verified all 11 Volley packs'
    foreach ($name in 'frost','split','jump','blade','seed','ripple','chain','link8','link16') {
        $path = Join-Path $root "examples\chain\$name.flight.json"
        $zip = Join-Path $root "samples\chain\$name-1.21.8.zip"
        $p = & $cli flight $path --namespace "fx$name" --out $zip --check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or !$p.battle.chain -or $p.chain.finished -ne $p.chain.spawned) { throw "Chain mismatch: $name" }
        if ($name -eq 'chain' -and ($p.chain.finished -ne 17 -or $p.chain.impacts -ne 3)) { throw 'Child totals mismatch' }
        if ($name -eq 'link16' -and ($p.chain.blocked -ne 56 -or $p.chain.peak_spawned -ne 10)) { throw 'Chain cap mismatch' }
    }
    Write-Output 'Verified all 9 Chain packs'
    foreach ($name in 'icecast','icemove','icewall','icecut','ice12') {
        $path = Join-Path $root "examples\seal\$name.skill.json"
        $zip = Join-Path $root "samples\seal\$name-1.21.8.zip"
        $p = & $cli skill $path --namespace "fx$name" --out $zip --check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or !$p.battle.skill -or $p.hits -ne $p.zones -or $p.dropped_sites) { throw "Skill mismatch: $name" }
        if ($name -eq 'ice12' -and ($p.shots -ne 96 -or $p.hits -ne 96)) { throw 'Skill concurrency mismatch' }
        $dir = Join-Path $root 'demo-project'
        $linked = & $cli skill (Join-Path $dir "content\mcfx-skills\$name.skill.json") --project $dir | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $linked.revision -ne $p.revision) { throw "Skill references differ: $name" }
    }
    Write-Output 'Verified all 5 Seal packs and their project references'
    foreach ($name in 'brfront','brexit','bredge','brmulti','brcross') {
        $path = Join-Path $root "examples\breach\$name.skill.json"
        $zip = Join-Path $root "samples\breach\$name-1.21.8.zip"
        $p = & $cli skill $path --namespace "fx$name" --out $zip --check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or !$p.battle.areas -or $p.dropped_sites -or $p.area_tests -ne $p.battle.decisions.Count) { throw "Breach mismatch: $name" }
        if ($name -eq 'brcross' -and ($p.area_tests -ne 288 -or $p.area_hits -ne 54 -or $p.area_repeat -ne 78)) { throw 'Crossfire accounting mismatch' }
        $linked = & $cli skill (Join-Path $dir "content\mcfx-skills\$name.skill.json") --project $dir | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $linked.revision -ne $p.revision) { throw "Breach references differ: $name" }
    }
    Write-Output 'Verified all 5 Breach packs and their project references'
    foreach ($name in 'txsteel','txember','txfrost','txstorm','txfour') {
        $path = Join-Path $root "examples\temper\$name.skill.json"
        $zip = Join-Path $root "samples\temper\$name-1.21.8.zip"
        $p = & $cli skill $path --namespace "fx$name" --out $zip --check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $p.particles.queues.Count -ne 3 -or $p.dropped_sites) { throw "Temper mismatch: $name" }
        if ($name -eq 'txfour' -and ($p.area_tests -ne 96 -or $p.area_hits -ne 24 -or $p.particle_commands -ne 2880 -or $p.requested_particles -ne 3240 -or $p.particles.types.Count -ne 9)) { throw 'Temper accounting mismatch' }
        $linked = & $cli skill (Join-Path $dir "content\mcfx-skills\$name.skill.json") --project $dir | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $linked.revision -ne $p.revision) { throw "Temper references differ: $name" }
    }
    Write-Output 'Verified all 5 Temper packs and their project references'
    foreach ($name in 'shcut','shrise','shspin','shcross','shfour') {
        $path = Join-Path $root "examples\shade\$name.skill.json"
        $zip = Join-Path $root "samples\shade\$name-1.21.8.zip"
        $p = & $cli skill $path --namespace "fx$name" --out $zip --check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $p.particles.queues.Count -ne 3 -or $p.dropped_sites) { throw "Shade mismatch: $name" }
        if ($name -eq 'shfour' -and ($p.area_tests -ne 96 -or $p.area_hits -ne 24 -or $p.particle_commands -ne 3612 -or $p.requested_particles -ne 3972 -or $p.particles.types.Count -ne 9)) { throw 'Shade accounting mismatch' }
        $linked = & $cli skill (Join-Path $dir "content\mcfx-skills\$name.skill.json") --project $dir | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $linked.revision -ne $p.revision) { throw "Shade references differ: $name" }
    }
    Write-Output 'Verified all 5 Shade packs and their project references'
    foreach ($name in 'vlightr','vlights','vlightd','vcurver','vcurves','vcurved','vbreakr','vbreaks','vbreakd','vrainr','vrains','vraind','veightr','veights','veightd','vproof') {
        $path = Join-Path $root "examples\veil\$name.skill.json"
        $zip = Join-Path $root "samples\veil\$name-1.21.8.zip"
        $p = & $cli skill $path --namespace "fx$name" --out $zip --check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or ($p.PSObject.Properties.Name -contains 'quality' -and $p.quality.missing) -or $p.dropped_sites) { throw "Veil mismatch: $name" }
        if ($name -eq 'veightd' -and ($p.area_tests -ne 384 -or $p.area_hits -ne 48 -or $p.particle_commands -ne 8238 -or $p.requested_particles -ne 8850)) { throw 'Veil accounting mismatch' }
        $linked = & $cli skill (Join-Path $dir "content\mcfx-skills\$name.skill.json") --project $dir | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $linked.revision -ne $p.revision) { throw "Veil references differ: $name" }
    }
    Write-Output 'Verified all 16 Veil packs and their project references'
    foreach ($name in 'astormf','astormr','astormo','araidr','araido','araidf','acombof','acombor','acomboo','aduelr','aduelo','aduelf','ahuntf','ahuntr','ahunto') {
        $path = Join-Path $root "examples\accord\$name.accord.json"
        $zip = Join-Path $root "samples\accord\$name-1.21.8.zip"
        $p = & $cli accord $path --namespace "g$name" --out $zip --check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or !$p.battle.accord -or $p.dropped_sites) { throw "Accord mismatch: $name" }
        if ($name -eq 'astormf' -and ($p.area_tests -ne 72 -or $p.area_hits -ne 66 -or $p.peak_sites -ne 154)) { throw 'Accord accounting mismatch' }
    }
    Write-Output 'Verified 15 Accord packs'
    foreach ($name in 'mhuntf','mhuntr','mhunto','mclashr','mclasho','mclashf','mchainf','mchainr','mchaino','mchaser','mchaseo','mchasef','micef','micer','miceo') {
        $path = Join-Path $root "examples\melee\$name.melee.json"
        $zip = Join-Path $root "samples\melee\$name-1.21.8.zip"
        $tape = Join-Path $root "samples\melee\$name.replay.json"
        $p = & $cli melee $path --namespace "j$name" --out $zip --check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or !$p.battle.melee -or $p.missing -or $p.done -ne $p.casts) { throw "Melee mismatch: $name" }
        $replay = & $cli melee $tape | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or !$replay.digest -or $replay.digest -ne $p.digest) {throw "Replay mismatch: $name"}
        if ($name -eq 'mhuntf' -and ($p.instances -ne 10 -or $p.hits -ne 96 -or $p.peak_sites -ne 108)) {throw 'Budget mismatch'}
    }
    Write-Output 'Verified 15 Melee packs and deterministic replays'
    foreach ($stem in 'tcut','tice','tbreak','tcross','tduel'){
        foreach ($policy in 'r','o','f'){
            $name=$stem+$policy
            $path=Join-Path $root "examples\trial\$name.trial.json"
            $zip=Join-Path $root "samples\trial\$name-1.21.8.zip"
            $p=& $cli trial $path --namespace "z$name" --out $zip --check | ConvertFrom-Json
            if ($LASTEXITCODE -ne 0 -or !$p.battle.trial -or $p.environment -ne 'practice'){throw "Trial mismatch: $name"}
            if ($name -eq 'tduelf' -and ($p.area_tests -ne 16 -or $p.area_hits -ne 12 -or $p.peak_sites -ne 155)){throw 'Duel mismatch'}
        }
    }
    $p=& $cli trial $path --mode game --namespace sword --out (Join-Path $root 'samples\trial\tduelf-game-1.21.8.zip') --check | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or $p.entry_points.Count -ne 4){throw 'Game library differs'}
    Write-Output 'Verified 15 Trial packs and live trigger library'
    foreach ($stem in 'cprobe','cfrost','csplit','cbreak','craid') {
        foreach ($variant in 'r','o','f') {
            $name = $stem + $variant
            $path = Join-Path $root "examples\clash\$name.trial.json"
            $pack = Join-Path $root "samples\clash\$name-1.21.8.zip"
            $tape = Join-Path $root "samples\clash\$name.replay.json"
            $p = & $cli trial $path --namespace "j$name" --out $pack --record $tape --check | ConvertFrom-Json
            if ($LASTEXITCODE -ne 0 -or !$p.battle.clash) { throw "Clash mismatch $name" }
            $q = & $cli trial $tape --timeline | ConvertFrom-Json
            if ($LASTEXITCODE -ne 0 -or $p.particle_commands -ne $q.particle_commands) { throw "Replay mismatch $name" }
            if ($name -eq 'csplitf' -and ($q.timeline.battle.receipts.result -join ',') -ne 'cast,state,cast,state') {throw 'Broken frost relay'}
            if ($name -eq 'craidf' -and ($q.timeline.battle.peak -ne 8 -or $q.area_hits -ne 8 -or $q.peak_requested -ne 159)) {throw 'Arena mismatch'}
        }
    }
    foreach ($name in 'craidf','csplitf') {
        & $cli trial (Join-Path $root "examples\clash\$name.trial.json") --namespace duel --mode game --out (Join-Path $root "samples\clash\$name-game-1.21.8.zip") --check | Out-Null
        if ($LASTEXITCODE -ne 0) {throw "Arena release mismatch $name"}
    }
    foreach ($key in 'practice','solo','score') {
        $suffix=@{practice=''; solo='1'; score='2'}[$key]
        & $cli trial (Join-Path $root 'examples\clash\cfref.trial.json') --namespace jcfref --mode $key --out (Join-Path $root "samples\clash\cfref$suffix-1.21.8.zip") --check | Out-Null
        if ($LASTEXITCODE -ne 0) {throw "Frost control mismatch $key"}
    }
    Write-Output 'Verified 20 Clash packs and 15 replays'
} finally {
    [Console]::OutputEncoding = $previousEncoding
}
$demo = Join-Path $root 'demo-project'
$preview = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $demo 'mcfx-preview.json') | ConvertFrom-Json
if ($preview.format -ne 'mcfx-preview-v1' -or $preview.effect -ne 'skim93') { throw 'Wrong Studio preview' }
$media = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'galleries.json') | ConvertFrom-Json
if ($media.format -ne 'mcfx-gallery-v1' -or $media.version -ne $releaseVersion -or $media.offline -isnot [bool]) {
    throw 'Missing release catalog'
}
$offline = $media.offline
foreach ($id in 'skim93','wing92','swallow91','flock90','bloom89','puff88','hall87','bell86','rain85','pearl84','skiff83','ferry82','lamp81','autumn80','frost79','snow78','reed77','willow76','kite75','leap74','edge73','swift72','classic') {
    $entry = $media.groups.$id
    if ($entry.file -ne "MCFX-Gallery-$id.zip" -or
        ($entry.sha256 -and ($entry.sha256 -notmatch '^[0-9a-f]{64}$' -or $entry.bytes -le 0))) {
        throw "Invalid optional gallery: $id"
    }
    if (!$offline -and (Test-Path -LiteralPath (Join-Path $root "observation\$id\index.html"))) {
        throw "Optional archive in core package: $id"
    }
}
if (!$offline -and (Test-Path -LiteralPath (Join-Path $root 'previews'))) {
    throw 'Unexpected video directory in core package'
}
$linked = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'examples\liu77_c.mcfx.json') | ConvertFrom-Json
foreach ($pair in @(@('gold', 'deep', 143), @('amber', 'pale', 152))) {
    $binding = ($linked.emitters | Where-Object { $_.id -eq $pair[0] }).source.settings.bind
    if ($binding.parent -ne $pair[1] -or $binding.release -ne $pair[2]) { throw "Bad leaf binding: $($pair[0])" }
}

foreach ($name in ($skim93Samples + $wing92Samples + $swallow91Samples + $flock90Samples + $bloom89Samples + $puff88Samples + $hall87Samples + $bell86Samples + $rain85Samples + $pearlSamples + $skiffSamples + $ferrySamples + $lampSamples + $autumnSamples + $frostSamples + $snowSamples + $reedSamples + $willowSamples + $kiteSamples + $leapSamples + $edgeSamples + $swiftSamples + $cloudSamples + $penSamples + $brushSamples + $inkSamples + $streamSamples + $lanternSamples + $bindiSamples + $blossomSamples)) {
    $source = Get-FileHash -LiteralPath (Join-Path $root "examples\$name.mcfx.json")
    $copy = Get-FileHash -LiteralPath (Join-Path $demo "content\mcfx\$name.mcfx.json")
    if ($source.Hash -ne $copy.Hash) { throw "Stale physics example in demo project: $name" }
    if (!$offline) { continue }
    if ($edgeSamples -contains $name) {
        $expectedCount = if ($name -like 'edge_*') { 32 } else { 27 }
        foreach ($view in 'front','side','detail','top') {
            $folder = Join-Path $root "observation\edge73\frames\$name\$view"
            $frames = @(Get-ChildItem -LiteralPath $folder -File -Filter '*.png' | Where-Object { $_.Name -match '^\d{4}\.png$' -and $_.Length -gt 0 })
            if ($frames.Count -ne $expectedCount) { throw "Incomplete contour frames: $name $view" }
        }
    }
    if ($swiftSamples -notcontains $name) { continue }
    foreach ($view in 'front','side','detail','top') {
        $folder = Join-Path $root "observation\swift72\frames\$name\$view"
        $frames = @(Get-ChildItem -LiteralPath $folder -File -Filter '*.png' | Where-Object { $_.Name -match '^\d{4}\.png$' -and $_.Length -gt 0 })
        if ($frames.Count -ne 27) { throw "Missing physics frames: $name $view" }
    }
}
foreach ($relative in 'gallery.html','Install-Gallery.ps1','docs\DISTRIBUTION.md','docs\FLEX.md',
                      'docs\WAKE93.md','docs\TRAIL921.md','docs\OBSERVER93.md','docs\trails-0921.json','docs\playback-0930.json',
                      'examples\SKIM93.md','examples\practice\free93.mcfx.json','examples\practice\free93.txt',
                      'examples\practice\sy921.mcfx.json','examples\trails921.py','tests\art93.rs',
                      'docs\SWARM92.md','docs\FRAMING.md','docs\OBSERVER92.md','docs\framing-0911.json','docs\playback-0920.json',
                      'examples\SWARM92.md','examples\practice\free92.mcfx.json','examples\practice\free92.txt','tests\art92.rs',
                      'docs\ENCOUNTER91.md','docs\OCCLUSION.md','docs\OBSERVER91.md','docs\occlusion-0901.json','docs\playback-0910.json',
                      'examples\SWALLOW91.md','examples\practice\free91.mcfx.json','examples\practice\free91.txt',
                      'tests\art91.rs','tests\encounter91.rs','tests\test_mcp_encounter.py',
                      'docs\FLIGHT90.md','docs\ISOLATION.md','docs\OBSERVER90.md','docs\isolation-0891.json','docs\playback-0900.json',
          'examples\FLOCK90.md','examples\practice\free90.mcfx.json','examples\practice\free90.txt',
          'docs\TIMELINE.md','docs\PHASE.md','docs\OBSERVER89.md','docs\grading-0881.json','docs\stems-0890.json','docs\playback-0890.json',
                      'examples\BLOOM89.md','examples\practice\free89.mcfx.json','examples\practice\free89.txt',
                      'tests\art89.rs','tests\timeline89.rs','tests\clock89.rs','tests\projection881.rs','docs\playback-0880.json',
                      'docs\COMPONENTS.md','docs\FIDELITY.md','docs\CACHE.md','docs\images\puff88.png','docs\grading-0871.json',
                      'examples\PUFF88.md','tests\art88.rs','tests\components88.rs','tests\fidelity871.rs','docs\playback-0870.json',
                      'docs\MODULATION.md','docs\RISK.md','docs\images\hall87.png','docs\grading-0861.json',
                      'examples\HALL87.md','tests\art87.rs','tests\modulation87.rs','tests\risk861.rs','docs\playback-0860.json',
                      'docs\PARAMETERS.md','docs\LAYERS.md','docs\images\bell86.png',
                      'examples\BELL86.md','tests\art86.rs','tests\params86.rs','tests\layers851.rs','docs\grading-0851.json',
                      'docs\RHYTHM.md','docs\RESPONSE-CLIPS.md','docs\images\rain85.png',
                      'docs\grading-0841.json','docs\playback-0850.json','examples\RAIN85.md','tests\art85.rs','tests\clips85.rs','tests\rhythm841.rs',
                      'docs\VISIBILITY.md','docs\REPLAY.md','docs\images\pearl84.png',
                      'docs\grading-0831.json','docs\playback-0840.json',
                      'examples\SKIFF83.md','tests\art83.rs','tests\ride83.rs','docs\RIDE.md','docs\images\skiff83.png',
                      'docs\ADAPTIVE.md','docs\grading-0821.json','docs\playback-0830.json',
                      'examples\FERRY82.md','tests\art82.rs','tests\light82.rs','docs\UNIFIED.md','docs\images\ferry82.png',
                      'docs\INSPECTION.md','docs\grading-0811.json','docs\playback-0820.json','docs\grading-0820.json',
                      'examples\LAMP81.md','tests\art81.rs','tests\light81.rs','docs\LIGHT.md',
                      'docs\PACING.md','docs\playback-0801.json','docs\playback-0810.json','docs\grading-0810.json',
                      'examples\AUTUMN80.md','tests\art80.rs','tests\color80.rs','docs\COLOR.md',
                      'docs\ANOMALY.md','docs\playback-0791.json','docs\playback-0800.json','docs\grading-0800.json',
                      'examples\autumn80\leaf.look.json',
                      'examples\FROST79.md','tests\art79.rs','tests\refine79.rs','docs\REFINE.md',
                      'docs\VANILLA.md','docs\playback-0781.json','docs\playback-0790.json',
                      'examples\SNOW78.md','tests\art78.rs','tests\motion78.rs','docs\MOTION.md',
                      'docs\ISOLATION.md','docs\playback-0771.json','docs\playback-0780.json',
                      'examples\REED77.md','tests\art77.rs','tests\flex77.rs',
                      'docs\SEGMENTS.md','docs\images\willow76.png','examples\WILLOW76.md','tests\screen76.rs','tests\art76.rs',
                      'docs\PULSE.md','docs\playback-0751.json','observation\pulse751\index.html','observation\willow76\pulse.json',
                      'docs\CONTINUITY.md','docs\images\kite75.png','examples\KITE75.md','tests\screen75.rs',
                      'docs\SCREEN.md','docs\SCREEN-ENGINE.md','docs\images\leap74.png','examples\LEAP74.md','docs\TRANSPORT.md','observation\transport731\index.html') {
    if (!$offline -and $relative.StartsWith('observation\')) { continue }
    if ((Get-Item -LiteralPath (Join-Path $root $relative)).Length -le 0) { throw "Empty file: $relative" }
}
$practiceSource = Join-Path $root 'examples\practice\free89.mcfx.json'
$practice = Get-Content -Raw -Encoding UTF8 -LiteralPath $practiceSource | ConvertFrom-Json
& $cli frame $practiceSource 195 | Out-Null
if ($LASTEXITCODE -ne 0 -or $practice.id -ne 'free89' -or $practice.timeline.duration_ticks -ne 196 -or
    $practice.emitters.Count -ne 1 -or ($practice.components[0].instances.timing.start -join ',') -ne '6,12' -or
    ($practice.components[0].instances.timing.to -join ',') -ne '184,184') {
    throw 'Invalid component timeline in free89'
}
function Test-Diagnostic {
    param([string]$Path, [string]$Expected)
    $file = Join-Path $root $Path
    if (!$offline -and !(Test-Path -LiteralPath $file)) { return }
    if ((Get-FileHash -LiteralPath $file).Hash -ne $Expected) { throw "Invalid diagnostic: $Path" }
}
$transport = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\playback-0731.json') | ConvertFrom-Json
if ($transport.version -ne '0.73.1' -or $transport.legacy.stalls -ne 3 -or $transport.legacy.longFrames -ne 6 -or
    $transport.pair.windows.Count -ne 3 -or $transport.pair.wsl.Count -ne 3) {
    throw 'Incomplete transport diagnosis'
}
$pulse = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\playback-0751.json') | ConvertFrom-Json
if ($pulse.version -ne '0.75.1' -or $pulse.counts.runs -ne 86 -or $pulse.counts.alerts -ne 11 -or
    $pulse.windows.Count -ne 7) {
    throw 'Incomplete playback baseline or incident windows'
}
Test-Diagnostic 'observation\transport731\transport.json' $transport.transportSha256
Test-Diagnostic 'observation\pulse751\pulse.json' $pulse.pulseSha256
$isolation = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\playback-0771.json') | ConvertFrom-Json
if ($isolation.version -ne '0.77.1' -or $isolation.counts.runs -ne 80 -or $isolation.warmup.runs -ne 8 -or
    $isolation.groups.Count -ne 8) {
    throw 'Incomplete isolation matrix'
}
foreach ($relative in 'isolation.json','index.html') {
    Test-Diagnostic "observation\isolation771\$relative" $isolation.sourceSha256.$relative
}
$old = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\playback-0760.json') | ConvertFrom-Json
Test-Diagnostic 'observation\willow76\pulse.json' $old.sourceSha256.'pulse.json'
# Older ledgers bind the compiler used during capture. Only compare installed
# ZIPs directly against the receipts produced by the current compiler.
$pacing = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\playback-0801.json') | ConvertFrom-Json
if ($pacing.version -ne '0.80.1' -or $pacing.counts.runs -ne 36 -or $pacing.warmup.runs -ne 12 -or
    $pacing.matrix.Count -ne 24 -or $pacing.groups.Count -ne 12 -or $pacing.excluded.Count -ne 2) {
    throw 'Missing display pacing evidence'
}
foreach ($group in $pacing.groups) {
    if ($group.runs.Count -ne 3 -or @($group.runs | Where-Object { $_.pacing.missing -ne 0 -or $_.watch.tick -ne 313 }).Count) {
        throw 'Missing frame pacing witness'
    }
}
# Match the sealed A/B/A runs to each local comparison page. The first trial
# ran on the 0.81.1 compiler, so use its own hashes for the old control.
function Test-LayerStudy {
    param([string]$Folder)
    $proof = Get-Content -LiteralPath (Join-Path $root 'docs\grading-0851.json') -Encoding UTF8 -Raw | ConvertFrom-Json
    if ($proof.format -ne 'mcfx-observer-layers-v1' -or $proof.passes -ne 39 -or
        ($proof.ticks -join ',') -ne '183,192,213,219,223,224,225,226,227,228,234,243' -or
        ($proof.views -join ',') -ne 'front,side,detail,top' -or ($proof.live.runs.slot -join ',') -ne 'A,B,C' -or
        ($proof.blocked.Count -gt 0 -and $null -ne $proof.recommendation) -or
        ($proof.live.alerts -gt 0 -and $proof.blocked -notcontains 'performance')) {
        throw 'Invalid layer study, playback record or decision'
    }
    foreach ($id in 'dew85_b','dew85_c') {
        if ($proof.originals.$id -ne (Get-FileHash -LiteralPath (Join-Path $root "examples\$id.mcfx.json")).Hash) {
            throw "Layer study input differs: $id"
        }
    }
    $page = Get-Content -LiteralPath (Join-Path $Folder 'index.html') -Encoding UTF8 -Raw
    $embedded = [regex]::Match($page, 'const r=(\{[^\r\n]+\});')
    if (!$embedded.Success -or
        ((($embedded.Groups[1].Value | ConvertFrom-Json) | ConvertTo-Json -Depth 48 -Compress) -cne ($proof | ConvertTo-Json -Depth 48 -Compress))) {
        throw 'Layer inspection reader and ledger differ'
    }
    $runs = @($proof.live.runs.run)
    foreach ($mode in 'vanilla','shader') {
        foreach ($group in 'full','water','spray') {
            $archive = $proof.modes.$mode.archives.$group
            $views = @(if ($group -eq 'full') { $proof.views } else { 'detail' })
            if ($archive.passes.Count -ne (3 * $views.Count) -or
                @($archive.images.psobject.Properties).Count -ne (36 * $views.Count)) {
                throw "Incomplete A/B/A layer captures: $mode $group"
            }
            $runs += $archive.passes.run
            foreach ($view in $views) {
                foreach ($tick in $proof.ticks) {
                    foreach ($slot in 'A','B','C') {
                        $file = "$mode-$group-$view-$tick-$slot.png"
                        if ((Get-FileHash -LiteralPath (Join-Path $Folder $file)).Hash -ne $archive.images.$file) {
                            throw "Layer image hash mismatch: $file"
                        }
                    }
                }
            }
        }
    }
    if ($runs.Count -ne 39 -or @($runs | Sort-Object -Unique).Count -ne 39 -or
        @(Get-ChildItem -LiteralPath $Folder -File).Count -ne 433) {
        throw 'Layer observations repeated or untracked files'
    }
    Write-Output 'Verified 432 layer stills, three playback receipts and the embedded inspection ledger'
}

function Test-InspectionTrial {
    param([string]$Folder, [string]$LedgerPath, [string]$Kind)
    $trial = Get-Content -LiteralPath (Join-Path $root $LedgerPath) -Encoding UTF8 -Raw | ConvertFrom-Json
    $sequence = $Kind -eq 'mcfx-event-rhythm-v1'
    $eventTrial = $sequence -or $Kind -eq 'mcfx-event-visibility-v1'
    $shotCount = if ($sequence) { 12 } else { 6 }
    if ($trial.format -ne $Kind -or ($trial.views -join ',') -ne 'front,side,detail,top' -or
        $trial.shots.Count -ne $shotCount -or ($trial.shots -join ',') -ne (($trial.shots | Sort-Object -Unique) -join ',') -or
        $null -ne $trial.recommended -or $trial.original -eq $trial.candidate -or
        $trial.candidate -notmatch '^[0-9a-f]{64}$') {
        throw "Invalid inspection trial: $LedgerPath"
    }
    if (!$eventTrial -and (!$trial.sampling.identical -or
        $trial.sampling.compared -ne 9138 -or $trial.sampling.output_recolored -le 0 -or
        $trial.sampling.output_resized -ne 0 -or $trial.sampling.moved -ne 0)) {
        throw "Invalid colour trial or sampling drift: $LedgerPath"
    }
    if ($sequence) {
        $packs = $trial.vanilla.packs
        if ($trial.id -ne 'win84_c' -or $trial.event -ne 'splash' -or ($trial.contacts -join ',') -ne '123,183,225' -or
            ($trial.shots -join ',') -ne '117,123,132,153,177,183,192,213,219,225,234,255' -or
            ($trial.packets -join ',') -ne '9138,9138' -or ($trial.peak -join ',') -ne '45,45' -or
            ($trial.water[0] -join ',') -ne '196,196,196' -or ($trial.water[1] -join ',') -ne '196,196,196' -or
            ($trial.shader.packs -join ',') -ne ($packs -join ',')) {
            throw 'Different event sequence, contact phases or budget'
        }
        $masks = @{}
    } elseif ($eventTrial) {
        $packs = $trial.vanilla.packs
        if ($trial.id -ne 'fly83_c' -or $trial.event -ne 'splash' -or $trial.contact -ne 207 -or
            ($trial.shots -join ',') -ne '201,207,210,216,225,237' -or $trial.selected -ne 'spread' -or
            ($trial.packets -join ',') -ne '9138,9138' -or ($trial.peak -join ',') -ne '45,45' -or
            $trial.water[0] -ne 490 -or $trial.water[1] -lt 1 -or $trial.water[1] -gt 490 -or
            ($trial.packs -join ',') -ne ($packs[0,1] -join ',') -or
            ($trial.shader.packs -join ',') -ne ($packs -join ',') -or
            $trial.vanilla.control -ne 4 -or $trial.shader.control -ne 4) {
            throw 'Missing the event visibility trial or the pre-contact controls'
        }
        $masks = @{}
    } elseif ($Kind -eq 'mcfx-visual-retest-v1') {
        $previous = 'docs\grading-0810.json'
        $expectedId = 'qiu81_c'
        if ($LedgerPath -eq 'docs\grading-0821.json') {
            $previous = 'docs\grading-0820.json'
            $expectedId = 'den82_c'
            if ($trial.strategy -ne 'balanced' -or $trial.shots -notcontains $trial.holdout -or
                $trial.holdout_ticks -notcontains $trial.holdout -or
                @($trial.corrected | Where-Object { $trial.holdout_ticks -contains $_ }).Count) {
                throw 'Lost the independent retest sample'
            }
        }
        $prior = Get-Content -LiteralPath (Join-Path $root $previous) -Encoding UTF8 -Raw | ConvertFrom-Json
        if ($trial.id -ne $expectedId -or $trial.original -ne $prior.original -or $trial.first -ne $prior.candidate -or
            $trial.candidate -eq $trial.first -or $trial.measured.Count -ne 2 -or
            ($trial.corrected -join ',') -ne ($trial.adjustment.protected -join ',') -or
            $trial.vanilla.previous -ne $prior.vanilla.profile -or $trial.shader.previous -ne $prior.shader.profile) {
            throw 'Lost the independent first pass or the corrective colour trial'
        }
        $packs = $trial.vanilla.packs
        if (($trial.shader.packs -join ',') -ne ($packs -join ',')) { throw 'Corrective trial used different packs' }
    } else {
        if ($ferrySamples -notcontains $trial.id -or $trial.query.id -ne $trial.id -or
            $trial.query.scope -ne 'light' -or !$trial.choice -or
            $trial.shots -notcontains $trial.holdout -or $trial.inspection.holdout -ne $trial.holdout) {
            throw 'Missing the targeted illumination trial or the held-out tick'
        }
        $packs = $trial.packs
    }
    if ((Get-FileHash -LiteralPath (Join-Path $root "examples\$($trial.id).mcfx.json")).Hash -ne $trial.original -or
        $packs.Count -ne 3 -or $packs[0] -ne $packs[2] -or $packs[0] -eq $packs[1] -or
        @($packs | Where-Object { $_ -notmatch '^[0-9a-f]{64}$' }).Count) {
        throw "Unverified A/B/A inputs: $LedgerPath"
    }
    $page = Get-Content -LiteralPath (Join-Path $Folder 'index.html') -Encoding UTF8 -Raw
    $embedded = [regex]::Match($page, 'const \{report:r,cells,unit,title\}=(\{[^\r\n]+\});')
    if (!$embedded.Success) { throw "Missing inspection data: $Folder" }
    $data = $embedded.Groups[1].Value | ConvertFrom-Json
    if ($data.unit -ne 24 -or @($data.cells.psobject.Properties.Name).Count -ne (8 * $shotCount) -or
        ($data.report | ConvertTo-Json -Depth 32 -Compress) -cne ($trial | ConvertTo-Json -Depth 32 -Compress)) {
        throw "Inspection page and ledger differ: $LedgerPath"
    }
    foreach ($renderer in 'vanilla','shader') {
        $rows = $trial.$renderer.frames
        if ($rows.Count -ne (4 * $shotCount) -or $trial.$renderer.profile -notmatch '^[0-9a-f]{64}$') {
            throw "Incomplete $renderer inspection"
        }
        $seen = @{}
        foreach ($shot in $rows) {
            $key = "$renderer-$($shot.view)-$($shot.tick)"
            if ($trial.shots -notcontains $shot.tick -or $trial.views -notcontains $shot.view -or
                $seen.ContainsKey($key) -or $null -eq $data.cells.$key) { throw "Invalid inspection frame: $key" }
            $seen[$key] = $true
            if ($eventTrial) {
                $region = "$($shot.view)-$($shot.tick)"
                $contact = if ($sequence) {
                    if ($shot.occurrence -notin 1,2,3) { throw "Missing event identity: $key" }
                    $trial.contacts[$shot.occurrence-1]
                } else { $trial.contact }
                if ($shot.offset -ne ($shot.tick - $contact) -or $shot.mask -notmatch '^[0-9a-f]{64}$' -or
                    ($renderer -eq 'shader' -and $masks[$region] -ne $shot.mask)) {
                    throw "Different contact offset or renderer mask: $key"
                }
                $masks[$region] = $shot.mask
            }
            $pixels = 0
            foreach ($cell in $data.cells.$key) { $pixels += $cell[2] }
            if ($pixels -ne $shot.pixels) { throw "Inspection pixel support differs: $key" }
            foreach ($slot in 'A','B','C') {
                $field = $slot + 'Sha'
                $image = Join-Path $Folder "$key-$slot.png"
                if ((Get-FileHash -LiteralPath $image).Hash -ne $shot.$field) {
                    throw "Inspection frame hash mismatch: $image"
                }
            }
        }
    }
    Write-Output "Verified $LedgerPath on both renderers with $(24*$shotCount) stills and $(8*$shotCount) local overlays"
}
# The historical share86 control and the grain-only candidate retain their
# original ZIPs. Their digests cannot be inferred from a current recompile.
function Test-RiskStudy {
    param([string]$Folder)
    $path = Join-Path $root 'docs\grading-0861.json'
    $text = Get-Content -LiteralPath $path -Encoding UTF8 -Raw
    $trial = $text | ConvertFrom-Json
    $base = '04fe86512b160bbadf09dd96fea70949401a1c488f4a76a20c2f7bb4eb0a5f29'
    $candidate = 'a77c2e18b38c42d9bc601d23631cf7cf051b0c239fb5ea204d2885ef1bae260d'
    if ($trial.format -ne 'mcfx-lifetime-risk-v1' -or $trial.version -ne '0.86.1' -or
        $trial.minecraft -ne '1.21.8' -or $trial.limit -ne 54 -or $trial.changed -le 0 -or
        $trial.base -ne $base -or $trial.variant -ne $candidate -or
        ($trial.shots -join ',') -ne '89,90,92,95,99,102,105,108,112,116,120,130,134,135,150,165,171,186,203,228' -or
        $trial.historical.live.Count -ne 3 -or $trial.replay.live.Count -ne 8 -or $trial.pair.live.Count -ne 3 -or
        $trial.replay.exact.Count -ne 1 -or $trial.pair.exact.Count -ne 3 -or
        ($trial.pair.live.pack -join ',') -ne "$base,$candidate,$base" -or
        ($trial.pair.exact.pack -join ',') -ne "$base,$candidate,$base" -or
        @($trial.replay.live | Where-Object { $_.pack -ne $base }).Count -ne 0 -or
        @($trial.historical.live | Where-Object { $_.t105 -contains 55 }).Count -eq 0) {
        throw 'Missing original lifetime alert, repeat session or A/B/A risk controls'
    }
    foreach ($series in $trial.historical,$trial.replay,$trial.pair) {
        $warnings = ($series.live | ForEach-Object { $_.warnings.Count } | Measure-Object -Sum).Sum
        if ($series.summary.runs -ne $series.live.Count -or $series.summary.warnings -ne $warnings -or
            $series.summary.over -ne @($series.live | Where-Object { $_.peak -gt 54 }).Count) {
            throw 'Lifetime receipt and warning counts differ'
        }
    }
    $events = $trial.events
    $detail = $events.totals.completeDetail
    if (($events.works.psobject.Properties.Name | Sort-Object) -join ',' -ne 'bell86,shw86_a,shw86_b,shw86_c' -or
        $events.phases.Count -ne 5 -or ($detail.missing -join ',') -ne '0,0,0,0,0') {
        throw 'Incomplete historical coverage for the five event phases'
    }
    foreach ($i in 0..4) {
        if (($detail.measured[$i] + $detail.uncertain[$i]) -ne 36) { throw "Missing phase $i" }
    }
    if (!$Folder) { return }
    $page = Get-Content -LiteralPath (Join-Path $Folder 'index.html') -Encoding UTF8 -Raw
    if ((Get-FileHash -LiteralPath (Join-Path $Folder 'report.json')).Hash -ne (Get-FileHash -LiteralPath $path).Hash -or
        !$page.Contains($text.TrimEnd().Replace('</','<\/')) -or !$page.Contains('id="events"') -or !$page.Contains('id="pair"') -or
        @($trial.images.psobject.Properties).Count -ne 60 -or @(Get-ChildItem -LiteralPath $Folder -File).Count -ne 62) {
        throw 'Lifetime risk gallery and ledger differ'
    }
    foreach ($slot in 'A','B','C') {
        foreach ($tick in $trial.shots) {
            $name = "$slot-$tick.png"
            if ((Get-FileHash -LiteralPath (Join-Path $Folder $name)).Hash -ne $trial.images.$name) {
                throw "Lifetime risk still differs: $name"
            }
        }
    }
    Write-Output 'Verified 60 lifetime comparison stills, 8 replay sessions and five event phases'
}
function Test-FidelityStudy {
    param([string]$Folder)
    $path = Join-Path $root 'docs\grading-0871.json'
    $text = Get-Content -LiteralPath $path -Encoding UTF8 -Raw
    $trial = $text | ConvertFrom-Json
    if ($trial.format -ne 'mcfx-dual-fidelity-v1' -or $trial.version -ne '0.87.1' -or
        $trial.source -ne 'chm87_a' -or $trial.candidate -ne 'chm87_c' -or
        $trial.sourceSha256 -ne (Get-FileHash -LiteralPath (Join-Path $root 'examples\chm87_a.mcfx.json')).Hash -or
        $trial.candidateSha256 -ne (Get-FileHash -LiteralPath (Join-Path $root 'examples\chm87_c.mcfx.json')).Hash -or
        $trial.historySha256 -ne (Get-FileHash -LiteralPath (Join-Path $root 'docs\playback-0870.json')).Hash -or
        $trial.audit.measured -ne 20 -or $trial.audit.opposed -ne 5 -or $trial.audit.insufficient -ne 4 -or
        ($trial.plan.order -join ',') -ne 'chm87_a,chm87_c,chm87_a' -or
        ($trial.plan.shots -join ',') -ne '123,124,126,132,133,183,184,192,193,225,226,234,235,243,298' -or
        ($trial.plan.views -join ',') -ne 'front,side,detail,top' -or $trial.retest.rows.Count -ne 60 -or
        $trial.retest.repeated.Count -ne 5 -or ($trial.retest.measured + $trial.retest.insufficient) -ne 60 -or
        $trial.lifetime.limit -ne 488 -or $trial.lifetime.exact.Count -ne 24 -or
        @($trial.lifetime.exact.run | Sort-Object -Unique).Count -ne 24 -or $trial.lifetime.newLiveRuns -ne 0 -or
        @($trial.images.psobject.Properties).Count -ne 360) {
        throw 'Missing dual-renderer support, lifetime evidence or original revision'
    }
    foreach ($key in 'vanilla','balanced','shader') {
        $decision = $trial.policy.$key
        if ($decision.attention -ne $decision.queue.Count -or $decision.status -ne 'blocked' -or
            $decision.blockers -notcontains 'missing') { throw "Incomplete fidelity decision: $key" }
    }
    if (!$Folder) { return }
    $page = Get-Content -LiteralPath (Join-Path $Folder 'index.html') -Encoding UTF8 -Raw
    if ((Get-FileHash -LiteralPath (Join-Path $Folder 'report.json')).Hash -ne (Get-FileHash -LiteralPath $path).Hash -or
        !$page.Contains($text.TrimEnd().Replace('</','<\/')) -or @(Get-ChildItem -LiteralPath $Folder -File).Count -ne 362) {
        throw 'Dual-renderer gallery and ledger differ'
    }
    foreach ($mode in 'vanilla','shader') {
        foreach ($view in $trial.plan.views) {
            foreach ($tick in $trial.plan.shots) {
                foreach ($slot in 'A','B','C') {
                    $name = "$mode-$view-$tick-$slot.png"
                    if ((Get-FileHash -LiteralPath (Join-Path $Folder $name)).Hash -ne $trial.images.$name) {
                        throw "Fidelity still differs: $name"
                    }
                }
            }
        }
    }
    Write-Output 'Verified 360 A/B/A stills on both renderers and five directional conflicts'
}
function Test-ProjectionStudy {
    param([string]$StudyName, [string]$Version, [string]$LedgerPath, [string[]]$SampleIds, [switch]$Current)
    $base = if ($offline) { 'observation' } else { 'gallery' }
    $study = Join-Path $root "$base\$StudyName"
    $play = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root $LedgerPath) | ConvertFrom-Json
    $pairedStills = $StudyName -in 'snow78','frost79','autumn80','lamp81','ferry82','skiff83','pearl84','rain85','bell86','hall87','puff88','bloom89','flock90','swallow91','wing92','skim93'
    $compact = $pairedStills -or $StudyName -eq 'reed77'
    $passes = if ($compact) {32} else {56}
    if ($play.version -ne $Version -or $play.exactRuns -ne $passes -or $play.liveRuns -lt $passes -or
        $play.runs.Count -ne $play.liveRuns -or (Get-Item -LiteralPath (Join-Path $study 'index.html')).Length -le 0) {
        throw "Incomplete projection archive: $StudyName"
    }
    if ($compact -or $StudyName -in 'kite75','willow76') {
        $incidentPath = Join-Path $study 'incidents.json'
        if ((Get-FileHash -LiteralPath $incidentPath).Hash -ne $play.sourceSha256.'incidents.json') {
            throw "Incident archive checksum mismatch: $StudyName"
        }
        $incidentData = Get-Content -Raw -Encoding UTF8 -LiteralPath $incidentPath | ConvertFrom-Json
        if ($incidentData.liveRuns -ne $play.liveRuns) { throw 'Incident coverage mismatch' }
    }
    $required = @('gallery/report.json','art.json','film.json','shader/film.json','playback.csv',
                  'diagnosis.json','server-clock/SHA256SUMS','repeats.json','schedules.json.gz','gaps.json')
    if ($StudyName -eq 'skim93') {
        $required += @('events.json','trail/profile.zip','shader/trail/profile.zip')
    }
    if ($pairedStills) {
        $required += 'server-clock/host.json'
        $stageNames = @($play.environmentSamples.stage | Sort-Object -Unique)
        if (($stageNames -join ',') -ne 'beforeLive,beforeShader,beforeStills,beforeVanilla,closed') {
            throw 'Missing runtime environment readings'
        }
    }
    foreach ($relative in $required) {
        if (!$play.sourceSha256.$relative) { throw "Unpinned media: $StudyName / $relative" }
    }
    foreach ($relative in $play.sourceSha256.psobject.Properties.Name) {
        $file = Join-Path $study ($relative -replace '^gallery/', '')
        if ((Get-FileHash -LiteralPath $file).Hash -ne $play.sourceSha256.$relative) {
            throw "Playback archive mismatch: $StudyName / $relative"
        }
    }
    foreach ($film in $StudyName, "$StudyName-shader") {
        $meta = if ($film -eq $StudyName) { 'film.json' } else { 'shader\film.json' }
        $record = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $study $meta) | ConvertFrom-Json
        if ($record.ticks.Count -ne 320 -or $record.fps -ne 20 -or
            (Get-FileHash -LiteralPath (Join-Path $study "$film.mp4")).Hash -ne $record.mp4Sha256) {
            throw "Invalid capture: $film"
        }
    }
    $groups = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $study 'art.json') | ConvertFrom-Json
    $allGroups = @($groups)
    if (!$compact) {
        $repeats = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $study 'repeats.json') | ConvertFrom-Json
        $allGroups += $repeats
    }
    $orders = @{
        leap = $SampleIds[0,1]; practice = $SampleIds[2,3,4]; rush = $SampleIds[5,6,7]
        echo = $SampleIds[6,7,5]; reprise = $SampleIds[7,5,6]
    }
    $order = if ($compact) {'leap,practice,rush'} else {'leap,practice,rush,echo,reprise'}
    if (($allGroups.name -join ',') -ne $order) { throw "Incomplete groups: $StudyName" }
    $frameCount = 0
    $shaderCount = 0
    if ($pairedStills) {
        $shotsInfo = (Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $study 'report.json') | ConvertFrom-Json).shaderStills
        if ($shotsInfo.renderer -ne 'complementary' -or $shotsInfo.exactRuns -ne $passes -or
            $play.shaderExactRuns -ne $passes -or $play.shaderImages -ne 192 -or
            $play.shaderGallerySha256 -ne $shotsInfo.sha256) { throw "Incomplete shader receipts: $StudyName" }
        $plainDigests = New-Object 'System.Collections.Generic.List[string]'
        $digests = New-Object 'System.Collections.Generic.List[string]'
    }
    foreach ($group in $allGroups) {
        $expected = if ($group.name -in 'leap','practice') { 27 } else { 32 }
        $frames = if ($group.name -in 'echo','reprise') { $group.name } else { 'frames' }
        if (($group.ids.id -join ',') -ne ($orders[$group.name] -join ',') -or $group.folder -ne $frames -or
            @($group.shots | Sort-Object -Unique).Count -ne $expected) { throw "Wrong capture schedule: $($group.name)" }
        foreach ($item in $group.ids) {
            $name = $item.id
            if ($Current -and (Get-FileHash -LiteralPath (Join-Path $root "samples\$name-1.21.8.zip")).Hash -ne $item.sha) {
                throw "Captured ZIP differs: $name"
            }
            $rows = @($play.runs | Where-Object { $_.group -eq $group.name -and $_.id -eq $name -and $_.test -eq 'profile' })
            if ($rows.Count -ne 4 -or (($rows.view | Sort-Object) -join ',') -ne 'detail,front,side,top' -or
                ($rows | Where-Object { $_.sha256 -ne $item.sha -or $_.packets -ne $item.particle_commands })) {
                throw "Capture receipts differ: $StudyName / $($group.name) / $name"
            }
            foreach ($view in 'front','side','detail','top') {
                $folder = Join-Path $study "$frames\$name\$view"
                $found = @(Get-ChildItem -LiteralPath $folder -File -Filter '*.png' | Where-Object { $_.Length -gt 0 })
                $shots = @($group.shots | ForEach-Object { '{0:D4}.png' -f $_ })
                if ((($found.Name | Sort-Object) -join ',') -ne ($shots -join ',')) {
                    throw "Incomplete screen frames: $name $view $($group.name)"
                }
                $frameCount += $found.Count
                if ($pairedStills) {
                    foreach ($image in $found) {
                        $hash = (Get-FileHash -LiteralPath $image.FullName).Hash.ToLowerInvariant()
                        $plainDigests.Add("$frames/$name/$view/$($image.Name)/$hash")
                    }
                    $moments = @($shotsInfo.shots.($group.name))
                    $sub = "shaded/$name/$view"
                    $pics = @(Get-ChildItem -LiteralPath (Join-Path $study $sub) -File -Filter '*.png')
                    if ($pics.Count -ne 6 -or @($moments | Sort-Object -Unique).Count -ne 6) {
                        throw "Incomplete shader set: $name $view"
                    }
                    foreach ($t in $moments) {
                        if ($group.shots -notcontains $t) { throw "Missing vanilla counterpart: $name $view $t" }
                        $png = '{0:D4}.png' -f $t
                        $hash = (Get-FileHash -LiteralPath (Join-Path $study "$sub/$png")).Hash.ToLowerInvariant()
                        if ($hash -eq (Get-FileHash -LiteralPath (Join-Path $folder $png)).Hash) {
                            throw "Identical renderers: $name $view $t"
                        }
                        $digests.Add("$sub/$png/$hash")
                        $shaderCount++
                    }
                }
            }
        }
    }
    $requiredFrames = if ($compact) {924} else {1692}
    if ($frameCount -ne $requiredFrames) { throw "Incomplete screen-space capture: $StudyName" }
    if ($pairedStills) {
        $plainDigests.Sort([StringComparer]::Ordinal)
        $digests.Sort([StringComparer]::Ordinal)
        $lf = [string][char]10
        $digest = [Security.Cryptography.SHA256]::Create()
        try {
            $hash = [BitConverter]::ToString($digest.ComputeHash([Text.Encoding]::ASCII.GetBytes(($plainDigests -join $lf) + $lf))).Replace('-','')
            if ($hash -ne $play.gallerySha256) {
                throw "Vanilla gallery hash mismatch: $StudyName"
            }
            $hash = [BitConverter]::ToString($digest.ComputeHash([Text.Encoding]::ASCII.GetBytes(($digests -join $lf) + $lf))).Replace('-','')
            if ($shaderCount -ne $play.shaderImages -or $hash -ne $play.shaderGallerySha256) {
                throw "Shader gallery hash mismatch: $StudyName"
            }
        } finally { $digest.Dispose() }
    }
    if ($StudyName -in 'autumn80','lamp81') {
        $gradeRoot = Join-Path $study 'grade'
        if ($StudyName -eq 'lamp81') {
            $file = 'docs\grading-0810.json'
            $kind = 'mcfx-light-a-b-a-v1'
            $onset = 54
            $edits = 1328
        } else {
            $file = 'docs\grading-0800.json'
            $kind = 'mcfx-colour-a-b-a-v1'
            $onset = 75
            $edits = 2140
        }
        $trial = Get-Content -LiteralPath (Join-Path $root $file) -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($trial.format -ne $kind -or $trial.first -ne $onset -or $trial.recolored -ne $edits -or
            $trial.compared -ne 9138 -or $trial.packs[0] -ne $trial.packs[2] -or $trial.packs[0] -eq $trial.packs[1] -or
            (Get-Item -LiteralPath (Join-Path $gradeRoot 'index.html')).Length -le 0) {
            throw 'MCP grading trial is missing a baseline or a verified reference'
        }
        foreach ($renderer in 'vanilla','shader') {
            if ($trial.$renderer.frames.Count -ne 24) { throw "Missing $renderer colour frames" }
            foreach ($shot in $trial.$renderer.frames) {
                foreach ($slot in 'A','B','C') {
                    $name = "$renderer-$($shot.view)-$($shot.tick)-$slot.png"
                    $field = $slot + 'Sha'
                    if ((Get-FileHash -LiteralPath (Join-Path $gradeRoot $name)).Hash -ne $shot.$field) {
                        throw "MCP grading trial screenshot differs: $name"
                    }
                }
            }
        }
        Write-Output 'Verified two baseline passes and the MCP candidate on 144 stills'
    }
    if ($StudyName -eq 'ferry82') {
        Test-InspectionTrial (Join-Path $study 'grade') 'docs\grading-0820.json' 'mcfx-unified-retest-v1'
        Test-InspectionTrial (Join-Path $study 'previous') 'docs\grading-0811.json' 'mcfx-visual-retest-v1'
        if (!(Get-Content -LiteralPath (Join-Path $study 'index.html') -Encoding UTF8 -Raw).Contains('href="grade/index.html"')) {
            throw 'Missing grade link in the new gallery'
        }
    }
    if ($StudyName -eq 'skiff83') {
        Test-InspectionTrial (Join-Path $study 'previous') 'docs\grading-0821.json' 'mcfx-visual-retest-v1'
        $reference = $play.baseline
        if ($reference.id -ne 'ferry82' -or ($reference.equivalent -join ',') -ne 'fly83_a,fly83_b' -or
            $reference.compared -ne 9138 -or $reference.moved -le 0 -or $reference.recolored -le 0 -or
            ($reference.layout -join ',') -ne 'fly83_a,fly83_b,fly83_c' -or
            !(Get-Content -LiteralPath (Join-Path $study 'index.html') -Encoding UTF8 -Raw).Contains('href="previous/index.html"')) {
            throw 'Missing water response or historical review'
        }
        foreach ($view in 'front','side','detail','top') {
            if (@($play.waterResponse.$view.psobject.Properties).Count -ne 6) {
                throw "Incomplete response study for $view"
            }
        }
    }
    if ($StudyName -eq 'puff88') {
        Test-FidelityStudy (Join-Path $study 'previous')
        $page = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $study 'index.html')
        foreach ($mark in 'href="previous/index.html"','href="previous/index.html#front-235"','href="previous/index.html#top-183"',
                          'data-start="96" data-end="222"','data-start="126" data-end="252"','data-start="156" data-end="282"') {
            if (!$page.Contains($mark)) { throw "Missing wind range or dual-renderer review link: $mark" }
        }
        $reference = $play.baseline
        $prior = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\playback-0870.json') | ConvertFrom-Json
        $original = @($prior.runs | Where-Object { $_.id -eq 'hall87' -and $_.test -eq 'profile' })
        if ($reference.id -ne 'hall87' -or ($reference.equivalent -join ',') -ne 'hl88_a,hl88_b' -or
            ($reference.layout -join ',') -ne 'hl88_a,hl88_b,hl88_c' -or $reference.compared -ne 9138 -or
            $reference.source -ne (Get-FileHash -LiteralPath (Join-Path $root 'examples\hall87.mcfx.json')).Hash -or
            $original.Count -ne 4 -or @($original | Where-Object { $_.sha256 -ne $reference.sha256 }).Count -ne 0 -or
            ($reference.contacts.linked -join ',') -ne '123,183,225' -or
            ($reference.contacts.moved -join ',') -ne '123,183,231' -or $reference.contacts.shift -ne 6 -or
            $reference.first -ge 123 -or $reference.timeline.Count -ne 320 -or $reference.retimed -le 0 -or
            $reference.changed -le 0 -or $reference.removed -ne $reference.changed -or
            ($reference.timeline | Measure-Object -Property added -Sum).Sum -ne $reference.changed -or
            ($reference.timeline | Measure-Object -Property removed -Sum).Sum -ne $reference.removed -or
            ($reference.timeline | Measure-Object -Property total -Sum).Sum -ne 9138 -or
            ($reference.timeline | Measure-Object -Property candidate -Sum).Sum -ne 9138 -or
            @($reference.timeline | Where-Object { $_.total -ne $_.candidate }).Count -ne $reference.retimed) {
            throw 'Linked hall control, retiming or conserved emission budget changed'
        }
    }
    if ($StudyName -eq 'hall87') {
        Test-RiskStudy (Join-Path $study 'previous')
        $page = Get-Content -LiteralPath (Join-Path $study 'index.html') -Encoding UTF8 -Raw
        foreach ($mark in 'href="previous/index.html"','href="previous/index.html#pair"','href="previous/index.html#events"',
                          'id="wind"','data-start="123" data-end="195"','data-start="183" data-end="255"','data-start="225" data-end="297"') {
            if (!$page.Contains($mark)) { throw "Missing time range or lifetime study link: $mark" }
        }
        $reference = $play.baseline
        $prior = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\playback-0860.json') | ConvertFrom-Json
        $original = @($prior.runs | Where-Object { $_.id -eq 'bell86' -and $_.test -eq 'profile' })
        if ($reference.id -ne 'bell86' -or ($reference.equivalent -join ',') -ne 'chm87_a' -or
            ($reference.layout -join ',') -ne 'chm87_a,chm87_b,chm87_c' -or $reference.compared -ne 9138 -or
            $reference.source -ne (Get-FileHash -LiteralPath (Join-Path $root 'examples\bell86.mcfx.json')).Hash -or
            $original.Count -ne 4 -or @($original | Where-Object { $_.sha256 -ne $reference.sha256 }).Count -ne 0 -or
            $reference.first -ne 123 -or $reference.timeline.Count -ne 320 -or
            $reference.changed -ne 1230 -or $reference.motion -ne 1230 -or $reference.tempo -ne 1230) {
            throw 'Wind bell control is missing or differs from the measured release'
        }
        foreach ($rows in @(@{items=$reference.timeline},@{items=$reference.timeline.motion},@{items=$reference.timeline.tempo})) {
            if ($rows.items.Count -ne 320 -or
                ($rows.items | Measure-Object -Property added -Sum).Sum -ne 1230 -or
                ($rows.items | Measure-Object -Property total -Sum).Sum -ne 9138 -or
                @($rows.items | Where-Object { $_.total -ne $_.candidate -or $_.removed -ne $_.added }).Count -ne 0) {
                throw 'Per-tick modulation budget or changed response count differs'
            }
        }
    }
    if ($StudyName -eq 'bell86') {
        Test-LayerStudy (Join-Path $study 'previous')
        $reference = $play.baseline
        if ($reference.id -ne 'rain85' -or ($reference.equivalent -join ',') -ne 'shw86_a' -or
            ($reference.layout -join ',') -ne 'shw86_a,shw86_b,shw86_c' -or $reference.compared -ne 9138 -or
            $reference.source -ne (Get-FileHash -LiteralPath (Join-Path $root 'examples\rain85.mcfx.json')).Hash -or
            $reference.changed -le 0 -or $reference.changed -gt 1230 -or $reference.timeline.Count -ne 320 -or
            $reference.motion -le 0 -or $reference.motion -gt 1230 -or $reference.tempo -le 0 -or $reference.tempo -gt 105 -or
            @($reference.timeline | Where-Object { $_.motion.total -ne $_.motion.candidate }).Count -ne 0 -or
            ($reference.timeline.motion | Measure-Object -Property added -Sum).Sum -ne $reference.motion -or
            ($reference.timeline.tempo | Measure-Object -Property added -Sum).Sum -ne $reference.tempo -or
            !(Get-Content -LiteralPath (Join-Path $study 'index.html') -Encoding UTF8 -Raw).Contains('href="previous/index.html"')) {
            throw 'Missing response-only motion and timing controls or different frame budget'
        }
    }
    if ($StudyName -eq 'rain85') {
        Test-InspectionTrial (Join-Path $study 'previous') 'docs\grading-0841.json' 'mcfx-event-rhythm-v1'
        $reference = $play.baseline
        if ($reference.id -ne 'pearl84' -or ($reference.equivalent -join ',') -ne 'dew85_a,dew85_b' -or
            ($reference.layout -join ',') -ne 'dew85_a,dew85_b,dew85_c' -or $reference.compared -ne 9138 -or
            $reference.changed -le 0 -or $reference.timeline.Count -ne 320 -or
            !(Get-Content -LiteralPath (Join-Path $study 'index.html') -Encoding UTF8 -Raw).Contains('href="previous/index.html"')) {
            throw 'Missing multi-layer event control or unexpected budget transfer'
        }
    }
    if ($StudyName -eq 'pearl84') {
        Test-InspectionTrial (Join-Path $study 'previous') 'docs\grading-0831.json' 'mcfx-event-visibility-v1'
        $reference = $play.baseline
        if ($reference.id -ne 'skiff83' -or ($reference.equivalent -join ',') -ne 'win84_a,win84_b' -or
            ($reference.layout -join ',') -ne 'win84_a,win84_b,win84_c' -or $reference.compared -ne 9138 -or
            $reference.changed -le 0 -or $reference.timeline.Count -ne 320 -or
            @($reference.timeline[0..122] | Where-Object { $_.changed }).Count -ne 0 -or
            ($reference.timeline | Measure-Object -Property added -Sum).Sum -ne $reference.changed -or
            ($reference.timeline | Measure-Object -Property removed -Sum).Sum -ne $reference.changed -or
            !(Get-Content -LiteralPath (Join-Path $study 'index.html') -Encoding UTF8 -Raw).Contains('href="previous/index.html"')) {
            throw 'Missing repeated-contact comparison or unexpected budget transfer'
        }
        foreach ($view in 'front','side','detail','top') {
            foreach ($moment in '72','123','150','183','225','243') {
                if ($null -eq $play.waterResponse.$view.$moment.pixels) {
                    throw "Missing repeated contact sample: $view / $moment"
                }
            }
        }
    }
    if ($StudyName -in 'swallow91','wing92','skim93') {
        # Match the exact mask inputs to the installed images and their own
        # renderer's empty frame. Never fill in an unphotographed tick.
        $images = switch ($StudyName) {
            'skim93' {
                $html = Get-Content -Encoding UTF8 -Raw -LiteralPath (Join-Path $study 'index.html')
                foreach ($mark in 'id="targets"','id="window"','id="eventNote"','id="trailTick"','id="previous"','id="alerts"') {
                    if (!$html.Contains($mark)) { throw "Missing motion gallery control: $mark" }
                }
                $play.response.rows
            }
            'wing92' { $play.framing.rows }
            default { $play.occlusion.rows }
        }
        foreach ($row in $images) {
            $kind = if ($row.mode -eq 'vanilla') { 'frames' } else { 'shaded' }
            $folder = Join-Path $study "$kind\$($row.id)\$($row.view)"
            $png = '{0:D4}.png' -f $row.tick
            if ((Get-FileHash -LiteralPath (Join-Path $folder $png)).Hash -ne $row.image -or
                (Get-FileHash -LiteralPath (Join-Path $folder '0001.png')).Hash -ne $row.blank) {
                throw "Contour evidence differs from installed image: $folder $png"
            }
        }
    }
    Write-Output "Verified $StudyName with $frameCount vanilla frames, $shaderCount shader frames, both films and the playback ledger"
}
if ($offline) {
    Test-ProjectionStudy 'leap74' '0.74.0' 'docs\playback-0740.json' $leapSamples
    Test-ProjectionStudy 'kite75' '0.75.0' 'docs\playback-0750.json' $kiteSamples
    Test-ProjectionStudy 'willow76' '0.76.0' 'docs\playback-0760.json' $willowSamples
    Test-ProjectionStudy 'reed77' '0.77.0' 'docs\playback-0770.json' $reedSamples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\snow78'))) {
    Test-ProjectionStudy 'snow78' '0.78.0' 'docs\playback-0780.json' $snowSamples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\frost79'))) {
    Test-ProjectionStudy 'frost79' '0.79.0' 'docs\playback-0790.json' $frostSamples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\autumn80'))) {
    Test-ProjectionStudy 'autumn80' '0.80.0' 'docs\playback-0800.json' $autumnSamples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\lamp81'))) {
    Test-ProjectionStudy 'lamp81' '0.81.0' 'docs\playback-0810.json' $lampSamples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\ferry82'))) {
    Test-ProjectionStudy 'ferry82' '0.82.0' 'docs\playback-0820.json' $ferrySamples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\skiff83'))) {
    Test-ProjectionStudy 'skiff83' '0.83.0' 'docs\playback-0830.json' $skiffSamples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\pearl84'))) {
    Test-ProjectionStudy 'pearl84' '0.84.0' 'docs\playback-0840.json' $pearlSamples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\rain85'))) {
    Test-ProjectionStudy 'rain85' '0.85.0' 'docs\playback-0850.json' $rain85Samples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\bell86'))) {
    Test-ProjectionStudy 'bell86' '0.86.0' 'docs\playback-0860.json' $bell86Samples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\hall87'))) {
    Test-ProjectionStudy 'hall87' '0.87.0' 'docs\playback-0870.json' $hall87Samples
} else {
    Test-RiskStudy
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\puff88'))) {
    Test-ProjectionStudy 'puff88' '0.88.0' 'docs\playback-0880.json' $puff88Samples
} else {
    Test-FidelityStudy
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\bloom89'))) {
    Test-ProjectionStudy 'bloom89' '0.89.0' 'docs\playback-0890.json' $bloom89Samples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\flock90'))) {
    Test-ProjectionStudy 'flock90' '0.90.0' 'docs\playback-0900.json' $flock90Samples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\swallow91'))) {
    Test-ProjectionStudy 'swallow91' '0.91.0' 'docs\playback-0910.json' $swallow91Samples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\wing92'))) {
    Test-ProjectionStudy 'wing92' '0.92.0' 'docs\playback-0920.json' $wing92Samples
}
if ($offline -or (Test-Path -LiteralPath (Join-Path $root 'gallery\skim93'))) {
    Test-ProjectionStudy 'skim93' $releaseVersion 'docs\playback-0930.json' $skim93Samples -Current
}
foreach ($relative in 'observation\edge73\edge73.mp4','observation\edge73\edge73-shader.mp4','observation\edge73\index.html','observation\edge73\report.json','examples\EDGE73.md','docs\playback-0730.json','MCP.md') {
    if (!$offline -and $relative.StartsWith('observation\')) { continue }
    if ((Get-Item -LiteralPath (Join-Path $root $relative)).Length -le 0) { throw "Empty file: $relative" }
}
if ($offline) {
    foreach ($round in 'echo','reprise') {
        foreach ($fish in 'swift_a','swift_b','swift_c') {
            foreach ($view in 'front','side','detail','top') {
                $folder = Join-Path $root "observation\swift72\$round\$fish\$view"
                $shots = @(1) + @(154..161) + @(182..189) + @(250..258) + @(273)
                foreach ($t in $shots) {
                    if ((Get-Item -LiteralPath (Join-Path $folder ('{0:D4}.png' -f $t))).Length -le 0) { throw "Incomplete comparison $round $fish $view" }
                }
            }
        }
    }
    foreach ($round in 'guard','reverse') {
        foreach ($fish in 'swift_a','swift_c','swift_d') {
            foreach ($view in 'front','side','detail','top') {
                $folder = Join-Path $root "observation\swift72\$round\$fish\$view"
                foreach ($f in '0139.png','0254.png') {
                    if ((Get-Item -LiteralPath (Join-Path $folder $f)).Length -le 0) { throw "Incomplete contour comparison $round $fish $view $f" }
                }
            }
        }
    }
}
foreach ($relative in 'observation\swift72\contour.json','observation\swift72\guard\swift_d.mcfx.json','observation\swift72\guard\legacy\swift_d-1.21.8.zip','docs\CADENCE.md','docs\CADENCE-ENGINE.md','docs\playback-0720.json','docs\images\swift72.png','examples\SWIFT72.md','observation\swift72\index.html','observation\swift72\swift72.mp4','observation\swift72\cadence.json','observation\swift72\schedules.json.gz','observation\swift72\gaps.json','observation\swift72\playback.csv','docs\TEMPORAL.md','docs\TEMPORAL-ENGINE.md','docs\playback-0710.json','examples\CLOUD71.md','docs\images\cloud71.png','observation\cloud71\index.html','observation\cloud71\cloud71.mp4','observation\cloud71\lan70.json','observation\cloud71\gaps.json','docs\IO.md','docs\playback-0691.json','observation\io691\index.html','observation\io691\summary.json','docs\PEN.md','docs\STROKE-ENGINE.md','docs\images\pen70.png','examples\PEN70.md','docs\playback-0700.json','observation\pen70\index.html','observation\pen70\pen70.mp4','observation\pen70\dian69.json','schema\pen-v1.schema.json','docs\BRUSH.md','docs\BRUSH-ENGINE.md','docs\images\brush69.png','examples\BRUSH69.md','examples\brush69.vision.json','docs\playback-0690.json','docs\playback-0681.json','docs\PAGES.md','observation\pages681\summary.json','observation\pages681\index.html','observation\brush69\index.html','observation\brush69\brush69.mp4','docs\CLIENT-JVM.md','docs\playback-0661.json','docs\playback-0670.json','observation\client67\summary.json','observation\client67\index.html','docs\GUIDANCE.md','docs\images\stream67.png','examples\STREAM67.md','observation\ink68\index.html','observation\ink68\ink68.mp4','docs\VISION.md','docs\images\ink68.png','examples\INK68.md','docs\playback-0680.json','docs\ALLOCATION.md','docs\JOBS.md','docs\playback-0671.json','observation\allocation68\summary.json','observation\allocation68\index.html','observation\stream67\stream67.mp4','docs\STABILITY.md','observation\stability\summary.json','observation\stability\index.html','docs\SPATIAL.md','docs\images\lantern66.png','examples\LANTERN66.md','observation\lantern66\index.html','observation\lantern66\lantern66.mp4','docs\EVENT-GROUPS.md','docs\GROUP-EDIT.md','docs\images\twins65.png','examples\TWINS65.md','observation\twins65\index.html','observation\twins65\twins65.mp4','docs\COMPACT.md','docs\MEMORY.md','observation\memory\index.html','observation\memory\summary.json','docs\EVENT-ANIMATION.md','docs\CLIP-EDIT.md','docs\images\blossom.png','examples\BLOSSOM.md','observation\blossom\index.html','observation\blossom\blossom.mp4','docs\EVENT-PATTERN.md','docs\images\lotus.png','examples\LOTUS.md','observation\lotus\index.html','observation\lotus\lotus.mp4','docs\SURFACE.md','docs\images\bamboo.png','examples\BAMBOO.md','observation\bamboo\index.html','observation\bamboo\bamboo.mp4','docs\INDEPENDENT.md','docs\images\eaves.png','examples\EAVES.md','observation\eaves\index.html','observation\eaves\eaves.mp4','docs\RECOVERY.md','docs\CONTACT.md','examples\CONTACT.md','observation\contact\index.html','observation\contact\contact.mp4') {
    if (!$offline -and $relative.StartsWith('observation\')) { continue }
    if ((Get-Item -LiteralPath (Join-Path $root $relative)).Length -le 0) { throw "Empty file: $relative" }
}
Write-Output "Verified demo project, optional gallery catalog, guides and diagnostics. Full offline media: $offline"
if ((& $cli --help | Out-String) -notmatch 'mcfx battle INPUT') {throw 'Missing CLI help'}
$catalog = & $cli project --project $demo --list | Out-String
if ($catalog -notmatch 'trials=.*tduelf') {throw 'Missing project loadout'}
$p=& $cli trial (Join-Path $demo 'content\mcfx-trials\tduelf.trial.json') --project $demo | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or $p.area_hits -ne 12){throw 'Invalid project skill links'}
if ($catalog -notmatch 'styles=.*ivory.*jade.*orchid.*peach') {throw 'Missing project styles'}
if ($catalog -notmatch 'skills=.*ice12.*icecast.*icecut.*icemove.*icewall') {throw 'Missing project skills'}
if ($catalog -notmatch 'flights=.*chain.*range16.*seeker.*volley') {throw 'Missing projectile documents'}
if ($catalog -notmatch 'battles=.*eclipse.*hunt.*landing') {throw 'Missing project battles'}
& $cli project --project $demo --check | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'Demo output differs on Windows' }
Write-Output 'Demo project verified'

# Send a complete read-only MCP exchange. Each line is one stdio message.
$source = Join-Path $demo 'content\mcfx\edge_a.mcfx.json'
$beforeMcp = (Get-FileHash -LiteralPath $source).Hash
$lineSource = Join-Path $demo 'content\mcfx\line74.mcfx.json'
$beforeLine = (Get-FileHash -LiteralPath $lineSource).Hash
# Match the installed example's manifest and observed ZIP to its real playback rows.
$bellSource = Join-Path $demo 'content\mcfx\bell86.mcfx.json'
$beforeBell = (Get-FileHash -LiteralPath $bellSource).Hash
$captureSource = Join-Path $demo 'content\mcfx\yz93_c.mcfx.json'
$beforeCapture = (Get-FileHash -LiteralPath $captureSource).Hash
$beforeHall = @{}
foreach ($name in 'shw86_c','hall87','air87','share86','chm87_c','puff88','ink88','hl88_b','hl88_c','bloom89','open89','light89','swal91','ring91','gy91_a','gy91_c','wing92','sy92_b','skim93') {
    $beforeHall[$name] = (Get-FileHash -LiteralPath (Join-Path $demo "content\mcfx\$name.mcfx.json")).Hash
}
function Get-PlaybackReceipts {
    param([string]$LedgerFile, [string]$Name, [string]$Version)
    $ledger = Get-Content -Raw -Encoding UTF8 -LiteralPath $ledgerFile | ConvertFrom-Json
    $captureRows = @($ledger.runs | Where-Object { $_.id -eq $Name -and $_.test -eq 'profile' })
    if ($ledger.version -ne $Version -or $ledger.exactRuns -ne 32 -or $ledger.liveRuns -lt 32 -or
        $captureRows.Count -ne 4 -or (($captureRows.view | Sort-Object) -join ',') -ne 'detail,front,side,top') {
        throw "Missing $Name live receipts"
    }
    $stages = $ledger.anomaly
    if ($stages.receipts -ne $ledger.liveRuns -or $stages.stageTicks -lt 11840 -or
        @($stages.runs | Where-Object { $_.ticks -ne $_.stageTicks }).Count -ne 0) {
        throw 'Incomplete stage diagnostics'
    }
    $coverage = $ledger.clientCoverage
    $windows = @($stages.runs | ForEach-Object { $_.incidents } | Where-Object { $null -ne $_ })
    if ($coverage.runs -ne $stages.receipts -or $coverage.windows -ne $windows.Count -or
        $coverage.measuredGc -ne @($windows | Where-Object { $null -ne $_.clientGcMs }).Count -or
        $coverage.measuredHost -ne @($windows | Where-Object { $null -ne $_.hostGapMs }).Count) {
        throw 'Mismatched client clock coverage'
    }
    foreach ($w in $windows) {
        if (($null -ne $w.clientGcMs -and ($null -eq $w.clockCoverage.clientGcMs -or
                $w.clientGcMs -ne $w.clockCoverage.clientGcMs)) -or
            ($null -ne $w.hostGapMs -and ($null -eq $w.clockCoverage.hostGapMs -or
                $w.hostGapMs -ne $w.clockCoverage.hostGapMs -or $w.clockCoverage.hostIntervals -lt 1))) {
            throw 'An unmeasured clock window was included in playback diagnosis'
        }
    }
    return $ledger
}
$null = Get-PlaybackReceipts (Join-Path $root 'docs\playback-0860.json') 'shw86_c' '0.86.0'
$null = Get-PlaybackReceipts (Join-Path $root 'docs\playback-0870.json') 'chm87_c' '0.87.0'
$historyFile = Join-Path $root 'docs\playback-0880.json'
$history88 = Get-PlaybackReceipts $historyFile 'hl88_c' '0.88.0'
$history89 = Get-PlaybackReceipts (Join-Path $root 'docs\playback-0890.json') 'pf89_c' '0.89.0'
$flockLedger = Join-Path $root 'docs\playback-0900.json'
$history90 = Get-PlaybackReceipts $flockLedger 'hc90_c' '0.90.0'
$swallowLedger = Join-Path $root 'docs\playback-0910.json'
$history91 = Get-PlaybackReceipts $swallowLedger 'gy91_c' '0.91.0'
$playback = Get-PlaybackReceipts (Join-Path $root 'docs\playback-0920.json') 'sy92_c' '0.92.0'
$motion93 = Get-PlaybackReceipts (Join-Path $root 'docs\playback-0930.json') 'yz93_c' $releaseVersion
# The core has the receipts even without a gallery. Historical archives keep
# their measured compiler digest; current sources are rebuilt above on Windows.
function Test-GroupPlayback {
    param($Ledger, [string[]]$Samples, [switch]$Current)
    if ($Ledger.minecraft -ne '1.21.8' -or $Ledger.shaderExactRuns -ne 32 -or $Ledger.shaderImages -ne 192 -or
        $Ledger.runs.Count -ne $Ledger.liveRuns -or $Ledger.anomaly.stageTicks -ne (400 * $Ledger.liveRuns) -or
        $Ledger.liveTicksPerRun.leap -ne 400 -or $Ledger.liveTicksPerRun.practice -ne 400 -or
        $Ledger.liveTicksPerRun.rush -ne 400 -or $Ledger.gallerySha256 -notmatch '^[0-9a-f]{64}$' -or
        $Ledger.shaderGallerySha256 -notmatch '^[0-9a-f]{64}$' -or $Ledger.gallerySha256 -eq $Ledger.shaderGallerySha256) {
        throw "Incomplete playback or renderer coverage: $($Ledger.version)"
    }
    $shaderPackets = 0
    foreach ($name in $Samples) {
        $rows = @($Ledger.runs | Where-Object { $_.id -eq $name })
        $firstPass = @($rows | Where-Object { $_.test -eq 'profile' })
        $zipHash = if ($Current) {
            (Get-FileHash -LiteralPath (Join-Path $root "samples\$name-1.21.8.zip")).Hash
        } else { $firstPass[0].sha256 }
        if ($zipHash -notmatch '^[0-9a-f]{64}$' -or (($firstPass.view | Sort-Object) -join ',') -ne 'detail,front,side,top' -or
            @($rows | Where-Object { $_.sha256 -ne $zipHash -or $_.packets -ne $plumeCosts[$name][1] }).Count) {
            throw "Live receipt coverage or pack mismatch: $name"
        }
        $shaderPackets += 4 * $plumeCosts[$name][1]
    }
    if ($Ledger.shaderPackets -ne $shaderPackets) { throw "Missing shader packets: $($Ledger.version)" }
}
Test-GroupPlayback $history90 $flock90Samples
Test-GroupPlayback $history91 $swallow91Samples
Test-GroupPlayback $playback $wing92Samples
Test-GroupPlayback $motion93 $skim93Samples -Current
$reference = $history90.baseline
$original = @($history89.runs | Where-Object { $_.id -eq 'bloom89' -and $_.test -eq 'profile' })
if ($reference.id -ne 'bloom89' -or $reference.compared -ne 9138 -or ($reference.equivalent -join ',') -ne 'hc90_a,hc90_b' -or
    ($reference.layout -join ',') -ne 'hc90_a,hc90_b,hc90_c' -or $reference.moved -le 0 -or
    $reference.timeline.Count -ne 320 -or ($reference.timeline | Measure-Object -Sum).Sum -ne $reference.moved -or
    $reference.source -ne (Get-FileHash -LiteralPath (Join-Path $root 'examples\bloom89.mcfx.json')).Hash -or
    $original.Count -ne 4 -or @($original | Where-Object { $_.sha256 -ne $reference.sha256 }).Count) {
    throw 'Missing or mismatched bloom89 references or formation changes'
}
$reference = $history91.baseline
$original = @($history90.runs | Where-Object { $_.id -eq 'flock90' -and $_.test -eq 'profile' })
$calibrationFile = Join-Path $root 'docs\occlusion-0901.json'
$calibration = Get-Content -Raw -Encoding UTF8 -LiteralPath $calibrationFile | ConvertFrom-Json
if ($reference.id -ne 'flock90' -or $reference.compared -ne 9138 -or ($reference.equivalent -join ',') -ne 'gy91_a' -or
    $reference.source -ne (Get-FileHash -LiteralPath (Join-Path $root 'examples\flock90.mcfx.json')).Hash -or
    $original.Count -ne 4 -or @($original | Where-Object { $_.sha256 -ne $reference.sha256 }).Count -or
    $calibration.format -ne 'mcfx-occlusion-0901-v1' -or $calibration.goosePack -ne $reference.sha256 -or
    $calibration.previousSha256 -ne (Get-FileHash -LiteralPath $flockLedger).Hash -or
    $history91.calibration.sha256 -ne (Get-FileHash -LiteralPath $calibrationFile).Hash -or
    $history91.calibration.flowerAlerts.Count -ne 6 -or $calibration.flowerAlerts.Count -ne 6) {
    throw 'Missing 0.90 flight baseline, visual warnings or calibration digest'
}
foreach ($alert in $calibration.flowerAlerts) {
    $same = @($history91.calibration.flowerAlerts | Where-Object { $_.view -eq $alert.view -and $_.tick -eq $alert.tick })
    foreach ($field in 'vanilla','shader','opposite','vanillaContrast','shaderContrast','vanillaVsLower','shaderVsLower') {
        if ($same.Count -ne 1 -or ($same[0].$field -join ',') -cne ($alert.$field -join ',')) {
            throw "Changed visual warning: $($alert.view) $($alert.tick) $field"
        }
    }
}
foreach ($pair in 'ab','ac','bc') {
    $diff = $reference.changes.$pair
    if ($diff.timeline.Count -ne 320 -or $diff.moved -le 0 -or $diff.moved -gt 9138 -or
        ($diff.timeline | Measure-Object -Sum).Sum -ne $diff.moved -or
        @($diff.timeline | Where-Object { $_ -gt 0 }).Count -ne $diff.changed) {
        throw "Missing or inconsistent goose motion comparison: $pair"
    }
}
$swallow = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'examples\swal91.mcfx.json') | ConvertFrom-Json
$masks = $history91.occlusion
if (($history91.motionKeys.tick -join ',') -ne ($swallow.components[0].motion.keys.tick -join ',') -or
    $masks.rows.Count -ne 156 -or ($masks.method.windows -join ',') -ne '3,12' -or
    $masks.method.fov -ne 77 -or ($masks.method.size -join ',') -ne '1280,720' -or
    $masks.method.radiusPx -ne 6 -or $masks.method.rgbThreshold -ne 32 -or
    $masks.borders.gy91_b.detail.tick -ne 159 -or $masks.borders.gy91_b.detail.member -ne 'west' -or
    $masks.borders.gy91_b.detail.distance -le $masks.method.radiusPx) {
    throw 'Missing encounter poses or contour evidence'
}
# Detect a duplicated camera/tick even if the total record count still matches.
foreach ($name in $swallow91Samples[5,6,7]) {
    foreach ($view in 'front','side','detail','top') {
        foreach ($mode in 'vanilla','shader') {
            $moments = if ($mode -eq 'vanilla') { '66,105,118,121,135,147,161,231' } else { '105,118,135,147,231' }
            $set = @($masks.rows | Where-Object { $_.id -eq $name -and $_.view -eq $view -and $_.mode -eq $mode })
            if ((($set.tick | Sort-Object) -join ',') -ne $moments) { throw "Wrong contour shots: $name $view $mode" }
            foreach ($row in $set) {
                if ($row.image -notmatch '^[0-9a-f]{64}$' -or $row.blank -notmatch '^[0-9a-f]{64}$' -or $row.image -eq $row.blank) {
                    throw "Missing or empty contour frame: $name $view $mode $($row.tick)"
                }
                foreach ($age in '3','12') {
                    $measurement = $row.windows.$age
                    if ($measurement.visible -le 0 -or $measurement.visible -gt $measurement.area -or
                        $measurement.ambiguous -gt $measurement.visible -or $measurement.ambiguous -gt $measurement.shared -or
                        ($measurement.unique.leader + $measurement.unique.west + $measurement.unique.east + $measurement.ambiguous) -ne $measurement.visible -or
                        [Math]::Abs($measurement.ratio - $measurement.ambiguous / $measurement.visible) -gt 0.000001) {
                        throw "Invalid measured contour: $name $view $mode $($row.tick) $age"
                    }
                }
            }
        }
    }
}
Write-Output 'Verified 8 encounter packs, 4 cameras, both renderer ledgers and 156 paired contour samples'
# Use the historical archive digest for calibration and the 0.92 manifest
# for playback. The unchanged control has a different package name.
$reference = $playback.baseline
$original = @($history91.runs | Where-Object { $_.id -eq 'swal91' -and $_.test -eq 'profile' })
$calibrationFile = Join-Path $root 'docs\framing-0911.json'
$calibration = Get-Content -Raw -Encoding UTF8 -LiteralPath $calibrationFile | ConvertFrom-Json
if ($reference.id -ne 'swal91' -or $reference.compared -ne 8624 -or ($reference.equivalent -join ',') -ne 'sy92_a' -or
    $reference.source -ne (Get-FileHash -LiteralPath (Join-Path $root 'examples\swal91.mcfx.json')).Hash -or
    $original.Count -ne 4 -or @($original | Where-Object { $_.sha256 -ne $reference.sha256 }).Count -or
    $calibration.format -ne 'mcfx-framing-0911-v1' -or $calibration.swallowPack -ne $reference.sha256 -or
    $calibration.previousSha256 -ne (Get-FileHash -LiteralPath $swallowLedger).Hash -or
    $playback.calibration.sha256 -ne (Get-FileHash -LiteralPath $calibrationFile).Hash -or
    $playback.calibration.trailAlerts.Count -ne 2 -or $calibration.trailAlerts.Count -ne 2 -or
    $playback.calibration.closeups.gy91_a -ne 146 -or $playback.calibration.closeups.gy91_b -ne 4 -or
    $playback.calibration.closeups.gy91_c -ne 27) {
    throw 'Missing swallow baseline, earlier crop or afterglow warnings'
}
foreach ($alert in $calibration.trailAlerts) {
    $same = @($playback.calibration.trailAlerts | Where-Object {
        $_.id -eq $alert.id -and $_.view -eq $alert.view -and $_.tick -eq $alert.tick -and $_.mode -eq $alert.mode
    })
    if ($same.Count -ne 1 -or $same[0].measured -ne $alert.measured -or $same[0].original -ne $alert.original) {
        throw "Changed afterglow warning: $($alert.mode) $($alert.view) $($alert.tick)"
    }
}
foreach ($pair in 'ab','ac','bc') {
    $diff = $reference.changes.$pair
    if ($diff.timeline.Count -ne 320 -or $diff.moved -le 0 -or $diff.moved -gt 8624 -or
        ($diff.timeline | Measure-Object -Sum).Sum -ne $diff.moved -or
        @($diff.timeline | Where-Object { $_ -gt 0 }).Count -ne $diff.changed -or
        ($diff.timeline[90..150] | Measure-Object -Sum).Sum -ne 0 -or $diff.timeline[195] -le 0) {
        throw "Missing split or changed crossing: $pair"
    }
}
$wing = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'examples\wing92.mcfx.json') | ConvertFrom-Json
$clips = $playback.formationClips
$masks = $playback.framing
if (($clips.id -join ',') -ne 'inlet,west,east,horizon' -or
    ($clips.start -join ',') -ne '0,73,73,192' -or ($clips.end -join ',') -ne '72,191,191,319' -or
    $masks.rows.Count -ne 156 -or ($masks.method.windows -join ',') -ne '1,3,12' -or
    ($masks.method.members -join ',') -ne 'swift,wingmate' -or
    $masks.method.fov -ne 77 -or ($masks.method.size -join ',') -ne '1280,720' -or
    $masks.method.radiusPx -ne 6 -or $masks.method.rgbThreshold -ne 32 -or $masks.method.backgroundTick -ne 1) {
    throw 'Incomplete formation or framing study'
}
for ($i = 0; $i -lt $clips.Count; $i++) {
    $authored = $wing.components[0].formation.clips[$i]
    if (($authored.members -join ',') -cne ($clips[$i].members -join ',') -or
        ($authored.keys.tick -join ',') -ne ($clips[$i].keys.tick -join ',')) {
        throw "Different membership or timing: $($clips[$i].id)"
    }
}
$regressions = 0
foreach ($view in 'front','side','detail','top') {
    foreach ($mode in 'vanilla','shader') {
        $moments = if ($mode -eq 'vanilla') { '90,120,171,192,195,222,231,252' } else { '90,120,171,195,252' }
        $control = @{}
        foreach ($name in $wing92Samples[5,6,7]) {
            $set = @($masks.rows | Where-Object { $_.id -eq $name -and $_.view -eq $view -and $_.mode -eq $mode })
            if ((($set.tick | Sort-Object) -join ',') -ne $moments) { throw "Wrong framing shots: $name $view $mode" }
            foreach ($row in $set) {
                if ($row.image -notmatch '^[0-9a-f]{64}$' -or $row.blank -notmatch '^[0-9a-f]{64}$' -or $row.image -eq $row.blank) {
                    throw "Missing framing evidence: $name $view $mode $($row.tick)"
                }
                foreach ($field in 'top','bottom','left','right') {
                    if ($null -eq $row.margin.$field -or $row.margin.$field -lt 0) { throw "Missing margin: $field" }
                }
                foreach ($age in '1','3','12') {
                    $measurement = $row.windows.$age
                    if ($measurement.visible -le 0 -or $measurement.visible -gt $measurement.area -or
                        $measurement.ambiguous -gt $measurement.visible -or $measurement.ambiguous -gt $measurement.shared -or
                        ($measurement.unique.swift + $measurement.unique.wingmate + $measurement.ambiguous) -ne $measurement.visible -or
                        [Math]::Abs($measurement.ratio - $measurement.ambiguous / $measurement.visible) -gt 0.000001) {
                        throw "Invalid measured framing: $name $view $mode $($row.tick) $age"
                    }
                }
                $ratio = $row.windows.'12'.ratio
                if ($name -eq 'sy92_a') {
                    $control[$row.tick] = $ratio
                } elseif ($ratio -gt $control[$row.tick]) {
                    $regressions++
                    $warn = @($masks.regressions | Where-Object {
                        $_.id -eq $name -and $_.view -eq $view -and $_.mode -eq $mode -and $_.tick -eq $row.tick
                    })
                    if ($warn.Count -ne 1 -or $warn[0].original -ne $control[$row.tick] -or $warn[0].measured -ne $ratio) {
                        throw "Missing afterglow warning: $name $view $mode $($row.tick)"
                    }
                }
            }
        }
    }
}
if ($masks.regressions.Count -ne $regressions) { throw 'Afterglow warning count mismatch' }
if ($masks.targeted.Count -ne 24 -or $masks.component -ne 'swift' -or $masks.minecraft -ne '1.21.8') {
    throw 'Missing targeted multi-camera observations'
}
foreach ($name in $wing92Samples[5,6,7]) {
    $src = Join-Path $root ("examples\$name.mcfx.json")
    if ((Get-FileHash -LiteralPath $src).Hash -ne $masks.sourceSha256.$name) { throw "Stale source for targeted study: $name" }
}
$targets = @{side=@(33,41,52,100,101);top=@(123);front=@(198);detail=@(198)}
$losses = 0
foreach ($view in $targets.Keys) {
    foreach ($time in $targets[$view]) {
        $set = @($masks.targeted | Where-Object {$_.view -eq $view -and $_.tick -eq $time -and $_.mode -eq 'vanilla'} | Sort-Object id)
        if (($set.id -join ',') -ne 'sy92_a,sy92_b,sy92_c') { throw "Incomplete targeted camera: $view $time" }
        $initial = $set[0].windows.'12'.ratio
        foreach ($frame in $set) {
            $score = $frame.windows.'12'
            if ($score.visible -le 0 -or [Math]::Abs($score.ratio - $score.ambiguous / $score.visible) -gt 0.000001) {
                throw "Invalid 12-tick count: $view $time"
            }
            if ($score.ratio -gt $initial) {
                $losses++
                $warning = @($masks.targetedRegressions | Where-Object {
                    $_.id -eq $frame.id -and $_.view -eq $view -and $_.tick -eq $time -and
                    $_.original -eq $initial -and $_.measured -eq $score.ratio
                })
                if ($warning.Count -ne 1) { throw "Missing targeted warning: $view $time" }
            }
        }
    }
}
if ($masks.targetedRegressions.Count -ne $losses) { throw 'Extra targeted warning' }
Write-Output "Verified 8 formation packs, 156 framing samples, 24 targeted samples, $regressions and $losses afterglow warnings"
$captureRows = @($motion93.runs | Where-Object { $_.id -eq 'yz93_c' -and $_.test -eq 'profile' })
# Begin 0.93 motion evidence. Keep this block usable against source ledgers
# even on machines without the optional galleries or Windows binaries.
$ref93 = $motion93.baseline
$prior93 = @($playback.runs | Where-Object { $_.id -eq 'wing92' -and $_.test -eq 'profile' })
if ($ref93.id -ne 'wing92' -or $ref93.compared -ne 9138 -or ($ref93.equivalent -join ',') -ne 'yz93_a' -or
    $ref93.source -ne (Get-FileHash -LiteralPath (Join-Path $root 'examples\wing92.mcfx.json')).Hash -or
    $prior93.Count -ne 4 -or @($prior93 | Where-Object { $_.sha256 -ne $ref93.sha256 }).Count -or
    $ref93.settings.nudges.Count -ne 7 -or ($ref93.settings.wakes.id -join ',') -ne 'glaze,amber,reunion') {
    throw 'Missing original flock or changed motion controls'
}
foreach ($pair in 'ab','ac','bc') {
    $delta93 = $ref93.changes.$pair
    if ($delta93.timeline.Count -ne 320 -or $delta93.moved -le 0 -or
        ($delta93.timeline | Measure-Object -Sum).Sum -ne $delta93.moved -or
        @($delta93.timeline | Where-Object { $_ -gt 0 }).Count -ne $delta93.changed) {
        throw "Broken per-tick motion comparison: $pair"
    }
}
$checks93 = @{
    skim93 = @(1090,1090,'61,61,91,91,121,121,151,151,181,181')
    touch93 = @(104,104,'91')
    tap93 = @(128,40,'106')
    pair93 = @(128,44,'105')
    chime93 = @(128,44,'104')
    yz93_a = @(0,0,'')
    yz93_b = @(0,0,'')
    yz93_c = @(505,505,'112,120,192')
}
$events93 = $motion93.motionEvents
$counts93 = @{}
if (@($events93.psobject.Properties.Name).Count -ne 8) { throw 'Wrong number of event sources' }
foreach ($name in $checks93.Keys) {
    $expected = $checks93[$name]
    $info = $events93.$name
    $input93 = Join-Path $root "examples\$name.mcfx.json"
    $component93 = (Get-Content -Raw -Encoding UTF8 -LiteralPath $input93 | ConvertFrom-Json).components[0]
    if ($info.sourceSha256 -ne (Get-FileHash -LiteralPath $input93).Hash -or $info.component -ne $component93.id -or
        $info.requested -ne $expected[0] -or $info.emitted -ne $expected[1] -or
        ($info.hits.tick -join ',') -ne $expected[2] -or
        ($info.hits | Where-Object { $_.points -le 0 -or $_.tick -gt $_.start -or $_.start -gt $_.end -or
            $_.end -ge 320 -or $component93.wakes.id -notcontains $_.rule })) {
        throw "Invalid wake schedule or source: $name"
    }
    $bins = [int[]]::new(320)
    foreach ($frame in $info.frames) {
        if ($frame.tick -lt 0 -or $frame.tick -ge 320 -or $bins[$frame.tick] -or !$frame.indices.Count -or
            @($frame.indices | Sort-Object -Unique).Count -ne $frame.indices.Count) {
            throw "Duplicate wake replacement: $name / $($frame.tick)"
        }
        $bins[$frame.tick] = $frame.indices.Count
    }
    if (($bins | Measure-Object -Sum).Sum -ne $info.emitted -or
        ($info.emitted -gt 0 -and ($info.hits | Measure-Object -Property points -Sum).Sum -ne $info.emitted)) {
        throw "Wrong event point allocation: $name"
    }
    $counts93[$name] = $bins
}
if ($ref93.changes.bc.rewritten -ne 505 -or
    ($ref93.changes.bc.edits -join ',') -ne ($counts93.yz93_c -join ',')) {
    throw 'The changed particle instructions do not match the event schedule'
}
$method93 = $motion93.response.method
if (($method93.windows -join ',') -ne '3,12' -or $method93.radius -ne 6 -or $method93.contrast -ne 32 -or
    $method93.backgroundTick -ne 1 -or $method93.control -ne 'yz93_b') {
    throw 'Wrong event projection method'
}
$byCamera = @{}
foreach ($row in $motion93.response.rows) {
    $label93 = "$($row.id)/$($row.mode)/$($row.view)/$($row.tick)"
    if ($byCamera.ContainsKey($label93) -or $row.image -notmatch '^[0-9a-f]{64}$' -or
        $row.blank -notmatch '^[0-9a-f]{64}$' -or $row.blank -eq $row.image) {
        throw "Duplicate or missing wake image: $label93"
    }
    $byCamera[$label93] = $row
}
# A trigger can fall on a silent tick. Check each projection against the
# actual borrowed points within its own exposure window.
$shots93 = @{
    leap = @(1,57,60,61,63,66,72,87,90,91,93,96,102,117,120,121,123,126,132,150,151,153,162,180,181,183,192)
    practice = @(1,60,72,84,90,96,99,102,104,105,106,108,111,114,117,120,123,126,129,132,138,144,153,171,192,216,228)
    rush = @(1,57,60,66,67,72,73,75,84,87,90,92,96,100,105,111,112,113,115,119,120,122,132,153,166,171,191,192,195,197,198,204)
}
$shaded93 = @{ leap=@(1,72,93,102,132,162); practice=@(1,90,108,114,120,132); rush=@(1,66,87,113,122,204) }
foreach ($name in 'skim93','touch93','tap93','pair93','chime93','yz93_c') {
    $group93 = if ($name -eq 'yz93_c') { 'rush' } elseif ($name -in 'skim93','touch93') { 'leap' } else { 'practice' }
    $bins = $counts93[$name]
    foreach ($mode in 'vanilla','shader') {
        $moments = if ($mode -eq 'vanilla') { $shots93[$group93] } else { $shaded93[$group93] }
        foreach ($at in $moments) {
            $long = ($bins[([Math]::Max(0,$at-11))..$at] | Measure-Object -Sum).Sum
            if (!$long) { continue }
            $short = ($bins[([Math]::Max(0,$at-2))..$at] | Measure-Object -Sum).Sum
            foreach ($view in 'front','side','top','detail') {
                $label93 = "$name/$mode/$view/$at"
                $row = $byCamera[$label93]
                if (!$row -or !$row.windows.'12') { throw "Missing event projection: $label93" }
                $byCamera.Remove($label93)
                foreach ($age in '3','12') {
                    $readout = $row.windows.$age
                    $amount = if ($age -eq '3') { $short } else { $long }
                    if (!$amount -and !$readout) { continue }
                    if (!$amount -or $readout.emissions -ne $amount -or $null -eq $readout.visible -or
                        $null -eq $readout.isolated -or $readout.visible -gt $readout.area -or
                        $readout.isolated -gt $readout.visible -or $readout.freeArea -gt $readout.area -or
                        $readout.isolated -gt $readout.freeArea -or $readout.isolated -lt 0 -or
                        ($name -eq 'yz93_c' -and ($null -eq $readout.before -or $null -eq $readout.beforeIsolated -or
                            $readout.before -gt $readout.area -or $readout.beforeIsolated -gt $readout.freeArea))) {
                        throw "Invalid wake reading: $label93 / $age"
                    }
                }
            }
        }
    }
}
if ($byCamera.Count -ne 0) { throw 'Unexpected response shots' }
$archive93 = Join-Path $root 'docs\trails-0921.json'
$old93 = Get-Content -Encoding UTF8 -Raw -LiteralPath $archive93 | ConvertFrom-Json
$cal93 = $motion93.calibration
$retest93 = $cal93.retest
if ($old93.format -ne 'mcfx-trails-0921-v1' -or
    $old93.previousSha256 -ne (Get-FileHash -LiteralPath (Join-Path $root 'docs\playback-0920.json')).Hash -or
    $cal93.sha256 -ne (Get-FileHash -LiteralPath $archive93).Hash -or
    $old93.rows.Count -ne 54 -or $cal93.rows.Count -ne 54 -or $retest93.rows.Count -ne 52 -or
    $old93.packs.sy92_b -ne $retest93.packs.sy92_b -or $retest93.packs.sy921 -notmatch '^[0-9a-f]{64}$' -or
    $retest93.changes.timeline.Count -ne 320 -or $retest93.changes.moved -le 0 -or
    ($cal93.method.windows -join ',') -ne '3,12' -or $cal93.method.view -ne 'side') {
    throw 'Missing side-view calibration or retest'
}
foreach ($mode in 'vanilla','shader') {
    $archiveName = if ($mode -eq 'vanilla') { 'trail/profile.zip' } else { 'shader/trail/profile.zip' }
    $record = $retest93.receipts.$mode
    if ($record.runs -ne 2 -or $record.frames -ne 28 -or $record.missing.Count -ne 0 -or
        $record.sha256 -ne $motion93.sourceSha256.$archiveName) {
        throw "Missing trail receipt: $mode"
    }
    foreach ($name in 'sy92_b','sy921') {
        $subset = @($retest93.rows | Where-Object { $_.id -eq $name -and $_.mode -eq $mode })
        if ((($subset.tick | Sort-Object) -join ',') -ne '33,41,52,90,100,101,120,171,192,195,222,231,252') {
            throw "Incorrect trail shots: $mode / $name"
        }
    }
}
for ($i=0; $i -lt 54; $i++) {
    $a93 = $old93.rows[$i]
    $b93 = $cal93.rows[$i]
    if ($a93.image -ne $b93.image -or $a93.blank -ne $b93.blank -or $a93.id -ne $b93.id -or
        $a93.mode -ne $b93.mode -or $a93.tick -ne $b93.tick -or $a93.visible -ne $b93.visible) {
        throw "Side-view archive changed at row $i"
    }
}
foreach ($row in ($cal93.rows + $retest93.rows)) {
    $total93 = 0
    foreach ($bin in 'bothRecent','coolRecent','warmRecent','bothOlder') {
        $points = $row.counts.$bin
        if ($null -eq $points -or $points -lt 0 -or $row.visible -le 0 -or
            [Math]::Abs($points / $row.visible - $row.shares.$bin) -gt 0.000001) {
            throw "Bad trail share: $($row.id) / $bin"
        }
        $total93 += $points
    }
    if ($total93 -gt $row.visible -or [Math]::Abs($total93 / $row.visible - $row.longRatio) -gt 0.000001) {
        throw "Bad long-window trail overlap: $($row.id)"
    }
}
Write-Output "Verified 8 motion packs, $($motion93.response.rows.Count) annotated event frames, 54 old and 52 new trail samples"
# End 0.93 motion evidence.
$receipt = @{
    manifest = @{
        id=$captureManifest.id; compiler_version=$captureManifest.compiler_version; minecraft_version=$captureManifest.minecraft_version
        input_sha256=$captureManifest.input_sha256; loop=$captureManifest.loop; duration_ticks=$captureManifest.duration_ticks
        stats=@{deployment=$captureManifest.stats.deployment;particle_commands=$captureManifest.stats.particle_commands;peak_sites=$captureManifest.stats.peak_sites}
    }
    pack = @{
        id='yz93_c';duration=320;loop=$false;sha256=$captureHash
        costs=@{particle_commands=$captureManifest.stats.particle_commands;peak_sites=$captureManifest.stats.peak_sites}
    }
    id='yz93_c';runs=$captureRows
}
$review = @{jsonrpc='2.0';id=10;method='tools/call';params=@{name='observer_review';arguments=$receipt}} | ConvertTo-Json -Compress -Depth 16
$gradeProof = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\grading-0820.json') | ConvertFrom-Json
if ($gradeProof.format -ne 'mcfx-unified-retest-v1' -or $ferrySamples -notcontains $gradeProof.id -or
    $gradeProof.query.id -ne $gradeProof.id -or $gradeProof.query.scope -ne 'light') {
    throw 'Invalid unified colour query in release'
}
# Compare the old candidate with its own compiler's signed-off baseline.
$priorCapture = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\playback-0820.json') | ConvertFrom-Json
$priorRows = @($priorCapture.runs | Where-Object { $_.test -eq 'profile' -and $_.id -eq $gradeProof.id })
$gradeSource = Join-Path $demo "content\mcfx\$($gradeProof.id).mcfx.json"
$retry = @{jsonrpc='2.0';id=24;method='tools/call';params=@{name='appearance_compare';arguments=$gradeProof.query}} | ConvertTo-Json -Compress -Depth 8
$fidelityJson = (Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\grading-0871.json')).Trim()
$fidelityRequest = '{"jsonrpc":"2.0","id":39,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"chm87_c","fidelity":{"priority":"balanced","ledger":' + $fidelityJson + '}}}}'
$phaseJson = (Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\grading-0881.json')).Trim()
$phaseProof = $phaseJson | ConvertFrom-Json
if ($phaseProof.format -ne 'mcfx-phase-v1' -or $phaseProof.version -ne '0.88.1' -or
    $phaseProof.minecraft -ne '1.21.8' -or $phaseProof.historySha256 -ne (Get-FileHash -LiteralPath $historyFile).Hash -or
    ($phaseProof.retest.ticks -join ',') -ne '1,225,228,231,234,240' -or $phaseProof.retest.images -ne 144 -or
    ($phaseProof.retest.order -join ',') -ne 'hl88_a,hl88_b,hl88_c' -or
    $phaseProof.summary.clock.measured -ne 16 -or $phaseProof.summary.phase.measured -ne 12 -or
    $phaseProof.serverClock.ticks -ne 9600 -or $phaseProof.serverClock.packets -ne 219312) {
    throw 'Incomplete or stale 0.88.1 phase retest ledger'
}
$phaseRequest = '{"jsonrpc":"2.0","id":46,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"hl88_c","phase":{"reference":225,"event":"east_pulse"},"phase_ledger":' + $phaseJson + '}}}'
$requests = @(
    '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}}'
    '{"jsonrpc":"2.0","method":"notifications/initialized"}'
    '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"cadence_compare","arguments":{"id":"edge_a","emitters":["tail_high","tail_low"],"variants":[{"name":"floor","settings":{"minimum":4}},{"name":"contour","settings":{"mode":"contour"}}]}}}'
    '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cadence_apply","arguments":{}}}'
    '{"jsonrpc":"2.0","id":4,"method":"tools/list","params":{}}'
    '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"selection_read","arguments":{"id":"fish_c","emitters":["tail_high","tail_low"],"tick":254}}}'
    '{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"viewport_capture","arguments":{"id":"line74","emitters":["practice"],"tick":96,"history_ticks":3}}}'
    '{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"contour_analyze","arguments":{"id":"fish_c","emitters":["tail_high","tail_low"],"tick":254}}}'
    '{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"stroke_repair","arguments":{"id":"line74","emitters":["practice"],"selection":{"start":91,"end":102,"arc":[0.52,0.76]},"variants":[{"name":"keep","action":"protect"},{"name":"detail","action":"density","strength":0.7}]}}}'
    '{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"experiment_history","arguments":{}}}'
    $review
    '{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"contour_optimize","arguments":{"id":"fin_a","emitters":["tail_high","tail_low"],"ticks":[250,258],"max_trials":3,"target_px":120,"max_missing_ticks":2,"limits":{"peak":42,"total":4546}}}}'
    '{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"observer_plan","arguments":{"id":"liu_a","emitters":["tail_high","tail_low"],"slow":[139,245],"fast":[246,250,258],"critical":[250,258]}}}'
    '{"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":"observer_plan","arguments":{"id":"liu_a","emitters":["tail_high","tail_low"],"views":["detail"],"slow":[139,245],"fast":[246,250,258],"critical":[250,258]}}}'
)
$requests += @(
    '{"jsonrpc":"2.0","id":14,"method":"tools/call","params":{"name":"motion_library","arguments":{"id":"breeze"}}}'
    '{"jsonrpc":"2.0","id":15,"method":"tools/call","params":{"name":"motion_read","arguments":{"id":"snow78","tick":142,"trace":{"layer":"rush","ticks":[61,142,169]}}}}'
    '{"jsonrpc":"2.0","id":16,"method":"tools/call","params":{"name":"motion_edit","arguments":{"id":"zhu78_a","edits":[{"op":"extract","motion":"gust","layer":"culm","matching":true,"link_releases":true}]}}}'
    '{"jsonrpc":"2.0","id":17,"method":"tools/call","params":{"name":"appearance_read","arguments":{"id":"frost79","emitters":["ray08"]}}}'
    '{"jsonrpc":"2.0","id":18,"method":"tools/call","params":{"name":"appearance_compare","arguments":{"id":"pin79"}}}'
    '{"jsonrpc":"2.0","id":19,"method":"tools/call","params":{"name":"runtime_analyze","arguments":{"id":"snow78","distances":[12,20,24,25]}}}'
    '{"jsonrpc":"2.0","id":20,"method":"tools/call","params":{"name":"appearance_read","arguments":{"id":"maple80","emitters":["north"],"library":"leaf"}}}'
    '{"jsonrpc":"2.0","id":21,"method":"tools/call","params":{"name":"appearance_compare","arguments":{"id":"link80","mode":"color","intent":"warm","background":"paper"}}}'
    '{"jsonrpc":"2.0","id":22,"method":"tools/call","params":{"name":"appearance_compare","arguments":{"id":"qiu81_c","mode":"color","intent":"contrast","scope":"light","style":"pool","guard":"balanced","span":32}}}'
    '{"jsonrpc":"2.0","id":23,"method":"tools/call","params":{"name":"appearance_read","arguments":{"id":"ferry82","emitters":["wood","high"]}}}'
    $retry
    '{"jsonrpc":"2.0","id":25,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"fly83_c","ticks":[204,207,210]}}}'
    '{"jsonrpc":"2.0","id":26,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"win84_c","ticks":[123,183,225]}}}'
    '{"jsonrpc":"2.0","id":27,"method":"tools/call","params":{"name":"ride_optimize","arguments":{"id":"fly83_c","focus":{"event":"splash","occurrence":1}}}}'
    '{"jsonrpc":"2.0","id":28,"method":"tools/call","params":{"name":"ride_retest","arguments":{"id":"pearl84","focus":{"event":"splash","occurrence":2,"offsets":[-6,0,3]},"renderer":"complementary","views":["side","top"]}}}'
    '{"jsonrpc":"2.0","id":29,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"rain85","clip":"pool","ticks":[123,183,225]}}}'
    '{"jsonrpc":"2.0","id":30,"method":"tools/call","params":{"name":"ride_optimize","arguments":{"id":"win84_c","sequence":{"event":"splash","preset":"balanced","joint":true}}}}'
    '{"jsonrpc":"2.0","id":31,"method":"tools/call","params":{"name":"ride_retest","arguments":{"id":"dew85_b","sequence":{"event":"splash"},"views":["front","side"]}}}'
    '{"jsonrpc":"2.0","id":32,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"bell86","ticks":[123,183,225]}}}'
    '{"jsonrpc":"2.0","id":33,"method":"tools/call","params":{"name":"ride_edit","arguments":{"id":"bell86","edits":[{"op":"set_parameter","id":"chime","param":"impact","key":"k123","value":0.8}]}}}'
    '{"jsonrpc":"2.0","id":34,"method":"tools/call","params":{"name":"ride_optimize","arguments":{"id":"shw86_c","sequence":{"event":"splash","preset":"balanced","offsets":[-1,0,3,9]},"parameter":{"clip":"pool","param":"rainfall"}}}}'
    '{"jsonrpc":"2.0","id":35,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"hall87","ticks":[123,183,225]}}}'
    '{"jsonrpc":"2.0","id":36,"method":"tools/call","params":{"name":"ride_optimize","arguments":{"id":"air87","modulation":{"id":"breathe","goals":[{"tick":90,"value":0.4}]}}}}'
    '{"jsonrpc":"2.0","id":37,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"share86","risk":{"observations":[{"tick":105,"alive":55},{"tick":105,"alive":46}]}}}}'
    '{"jsonrpc":"2.0","id":38,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"puff88","component":"flower","ticks":[96,126,156]}}}'
    $fidelityRequest
    '{"jsonrpc":"2.0","id":40,"method":"tools/call","params":{"name":"ride_optimize","arguments":{"id":"hl88_b","component":{"id":"bells","copy":"east","event":"east_pulse","tick":231,"max_shift":6}}}}'
    '{"jsonrpc":"2.0","id":41,"method":"tools/call","params":{"name":"ride_edit","arguments":{"id":"ink88","edits":[{"op":"set_copy","id":"motif","copy":"mid","values":{"tint":[0.4,0.7,0.8]}}]}}}'
    '{"jsonrpc":"2.0","id":42,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"bloom89","ticks":[0,21,42,249]}}}'
    '{"jsonrpc":"2.0","id":43,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"open89","ticks":[120]}}}'
    '{"jsonrpc":"2.0","id":44,"method":"tools/call","params":{"name":"ride_edit","arguments":{"id":"light89","ticks":[0,8,12],"edits":[{"op":"sequence_component","id":"motif","plan":{"kind":"order","step":6}},{"op":"component_timing","id":"motif","copy":"mid","timing":{"start":3}}]}}}'
    '{"jsonrpc":"2.0","id":45,"method":"tools/call","params":{"name":"ride_optimize","arguments":{"id":"light89","stagger":{"id":"motif","window":6}}}}'
    $phaseRequest
    '{"jsonrpc":"2.0","id":47,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"swal91","ticks":[90,120,150,252],"flight":"swift","encounter":{"id":"swift"}}}}'
    '{"jsonrpc":"2.0","id":48,"method":"tools/call","params":{"name":"ride_optimize","arguments":{"id":"gy91_a","ticks":[105,118,135,147],"encounter":{"id":"goose","settings":{"mode":"auto","view":"side","gap":0.45,"limit":1.6}}}}}'
    '{"jsonrpc":"2.0","id":49,"method":"tools/call","params":{"name":"ride_edit","arguments":{"id":"ring91","ticks":[120],"edits":[{"op":"correction_key","id":"ink","copy":"second","tick":120,"key":{"tick":120,"offset":[-3.75,0.1,0],"bank":8}}],"encounter":{"id":"ink"}}}}'
    '{"jsonrpc":"2.0","id":50,"method":"tools/call","params":{"name":"ride_retest","arguments":{"id":"gy91_c","encounter":{"id":"goose"},"views":["side","top"],"renderer":"vanilla"}}}'
    '{"jsonrpc":"2.0","id":51,"method":"tools/call","params":{"name":"ride_retest","arguments":{"id":"gy91_c","encounter":{"id":"goose"},"views":["side","top"],"renderer":"complementary"}}}'
    '{"jsonrpc":"2.0","id":52,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"wing92","ticks":[72,73,105,191,192],"formation":"swift"}}}'
    '{"jsonrpc":"2.0","id":53,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"skim93","ticks":[61,91],"wake":"swift"}}}'
    '{"jsonrpc":"2.0","id":54,"method":"tools/call","params":{"name":"ride_read","arguments":{"id":"sy92_b","trail":{"id":"swift","member":"wingmate","other":"swift","view":"side","tick":33,"start":14,"end":34}}}}'
)
$previousEncoding = [Console]::OutputEncoding
try {
    [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
    $previousPipeEncoding = $OutputEncoding
    $OutputEncoding = [Console]::OutputEncoding
    $messages = @($requests | & $cli mcp --project $demo | ForEach-Object { $_ | ConvertFrom-Json })
    $mcpExit = $LASTEXITCODE
    # List capabilities on the write-enabled endpoint without sending a write operation.
    $writeMessages = @($requests[0,1,4] | & $cli mcp --project $demo --write | ForEach-Object { $_ | ConvertFrom-Json })
    if ($LASTEXITCODE -ne 0 -or $writeMessages.Count -ne 2 -or $writeMessages[1].result.tools.Count -ne 57 -or
        $writeMessages[1].result.tools.name -notcontains 'cadence_apply' -or
        $writeMessages[1].result.tools.name -notcontains 'motion_apply' -or
        $writeMessages[1].result.tools.name -notcontains 'motion_undo' -or
        $writeMessages[1].result.tools.name -notcontains 'appearance_apply' -or
        $writeMessages[1].result.tools.name -notcontains 'appearance_undo' -or
        $writeMessages[1].result.tools.name -notcontains 'ride_apply' -or
        $writeMessages[1].result.tools.name -notcontains 'ride_undo' -or
        $writeMessages[1].result.tools.name -notcontains 'motion_store') {
        throw 'Unexpected write-enabled MCP tool catalog'
    }
} finally {
    [Console]::OutputEncoding = $previousEncoding
    $OutputEncoding = $previousPipeEncoding
}
if ($mcpExit -ne 0 -or $messages.Count -ne 54 -or $messages[0].result.serverInfo.version -ne $releaseVersion -or
    $messages[1].result.isError -ne $false -or
    $messages[2].error.code -ne -32602 -or (Get-FileHash -LiteralPath $source).Hash -ne $beforeMcp) {
    throw 'Read-only MCP handshake, planning or write guard failed'
}
$variants = $messages[1].result.structuredContent.variants
if ($variants.Count -ne 2 -or $null -eq $variants[1].metrics.layers[0].contour.side.gap) {
    throw 'Missing MCP contour comparison'
}
foreach ($candidate in $variants) {
    if (!$candidate.eligible -or $candidate.metrics.source.particle_commands -ne 4546 -or
        $candidate.metrics.source.peak_sites -ne 42 -or $candidate.metrics.lifetime.confidence_percent -ne 90) {
        throw "MCP prediction mismatch: $($candidate.name)"
    }
}
Write-Output 'Verified lifetime ranges and read-only MCP contour comparison'
$tools = $messages[3].result.tools
if ($tools.Count -ne 44 -or $tools.name -contains 'ride_apply' -or $tools.name -contains 'ride_undo' -or $tools.name -notcontains 'appearance_retest' -or $tools.name -contains 'cadence_apply') { throw 'Unexpected read-only MCP tool count' }
foreach ($name in 'ride_optimize','ride_retest','ride_read','ride_edit','ride_preview','runtime_analyze','appearance_read','appearance_compare','appearance_preview','motion_read','motion_library','motion_edit','motion_preview','selection_read','viewport_capture','contour_analyze','contour_optimize','stroke_repair','candidate_compare','candidate_render','experiment_history','observer_review','observer_plan') {
    if ($tools.name -notcontains $name) { throw "Missing MCP tool: $name" }
}
foreach ($msg in $messages[4..53]) {
    if ($msg.result.isError -ne $false) { throw "MCP failed: $($msg.id) $($msg.result.content[0].text)" }
}
$water = $messages[52].result.structuredContent.wake
$side = $messages[53].result.structuredContent.trail.focus
if ($water.component -ne 'swift' -or $water.emitted -ne 1090 -or $water.requested -ne 1090 -or
    ($water.hits.tick -join ',') -ne '61,61,91,91,121,121,151,151,181,181' -or
    ($water.frames.tick -join ',') -ne '61,91' -or $side.view -ne 'side' -or $side.tick -ne 33 -or
    $side.member -ne 'wingmate' -or $side.other -ne 'swift' -or $side.total -le 0 -or $side.total -gt 1 -or
    $side.area -le 0 -or $side.counts.Count -ne 4 -or $null -ne $side.points) {
    throw 'MCP wake or side-view trail attribution mismatch'
}
$formation = $messages[51].result.structuredContent.formation
if ($formation.id -ne 'swift' -or ($formation.clips.id -join ',') -ne 'inlet,west,east,horizon' -or
    ($formation.samples.tick -join ',') -ne '72,73,105,191,192' -or
    ($formation.samples[0].active -join ',') -ne 'inlet' -or
    ($formation.samples[1].active -join ',') -ne 'west,east' -or
    ($formation.samples[3].active -join ',') -ne 'west,east' -or
    ($formation.samples[4].active -join ',') -ne 'horizon' -or
    @($formation.samples | Where-Object { $_.positions.Count -ne 5 }).Count -ne 0) {
    throw 'MCP formation does not cover both transitions'
}
foreach ($index in 0,3) {
    $prior = $formation.samples[$index].positions
    $next = $formation.samples[$index+1].positions
    foreach ($member in 0..4) {
        foreach ($axis in 0..2) {
            if ([Math]::Abs($prior[$member][$axis] - $next[$member][$axis]) -gt 0.000001) {
                throw "MCP pivot jump for member $member after tick $($formation.samples[$index].tick)"
            }
        }
    }
}
$swift = $messages[46].result.structuredContent
$exam = $swift.encounter
if ($swift.flight.method -ne 'swept_pivots' -or $swift.flight.positions.Count -ne 2 -or
    $exam.id -ne 'swift' -or !$exam.estimated -or $exam.redraw_ticks -ne 3 -or $exam.history_ticks -ne 12 -or
    ($exam.frames.tick -join ',') -ne '90,120,150,252' -or ($exam.settings.rules.kind -join ',') -ne 'meet,follow' -or
    $exam.tracks.wingmate.keys.tick -notcontains 120 -or $exam.peak -ne 32 -or $exam.total -ne 8624 -or
    (($exam.views.view | Sort-Object) -join ',') -ne 'detail,front,side,top') {
    throw 'Swallow rules, correction key, motion or contour diagnostics differ'
}
$goose = $messages[47].result.structuredContent
$fit91 = $goose.visual
if (!$goose.eligible -or !$goose.requires_preview -or $goose.proposal -notlike 'ride-*' -or
    $fit91.component -ne 'goose' -or !$fit91.changed -or !$fit91.requires_visual_retest -or
    $fit91.settings.view -ne 'side' -or $fit91.keys -le 0 -or $fit91.trials.Count -lt 2 -or
    $fit91.after.score -ge $fit91.before.score -or ($fit91.after.frames.tick -join ',') -ne '105,118,135,147' -or
    $fit91.before.total -ne 9138 -or $fit91.after.total -ne 9138 -or $fit91.after.peak -ne 45 -or
    $fit91.before.upper -ne $fit91.after.upper -or $fit91.after.upper -gt 488) {
    throw 'Multi-view avoidance proposal did not improve the original within budget'
}
$orbit91 = $messages[48].result.structuredContent
$placed = $orbit91.review.encounter.tracks.second.keys
if (!$orbit91.eligible -or !$orbit91.requires_preview -or $orbit91.proposal -notlike 'ride-*' -or
    $orbit91.metrics.source.particle_commands -ne 948 -or $placed.Count -ne 1 -or
    $placed[0].tick -ne 120 -or $placed[0].bank -ne 8 -or $placed[0].offset[0] -ne -3.75) {
    throw 'Staged orbit correction was not reflected in the MCP review'
}
foreach ($i in 49,50) {
    $plan91 = $messages[$i].result.structuredContent
    $renderer = if ($i -eq 49) { 'vanilla' } else { 'complementary' }
    if ($plan91.format -ne 'mcfx-encounter-plan-v1' -or $plan91.id -ne 'gy91_c' -or
        $plan91.component -ne 'goose' -or $plan91.compiler -ne $releaseVersion -or $plan91.renderer -ne $renderer -or
        !$plan91.estimated -or $plan91.duration -ne 320 -or ($plan91.views -join ',') -ne 'side,top' -or
        ($plan91.schedule -join ',') -ne 'original,candidate,original' -or $plan91.passes -ne 6 -or
        $plan91.diagnostics.Count -ne 2 -or $plan91.ticks.Count -lt 1 -or $null -ne $plan91.texts -or
        ($plan91.ticks -join ',') -ne ($messages[49].result.structuredContent.ticks -join ',')) {
        throw "Encounter retest lacks aligned peak windows: $renderer"
    }
}
Write-Output 'Verified MCP encounter diagnostics, correction staging, avoidance and paired retest plans'
$lotus = $messages[41].result.structuredContent.component_timeline.rows
$rates = $messages[42].result.structuredContent.component_timeline.rows
if ($lotus.Count -ne 3 -or $lotus[0].id -ne 'lotus' -or $lotus[1].copy -ne 'mid' -or $lotus[2].copy -ne 'east' -or
    ($lotus.timing.start -join ',') -ne '0,21,42' -or $null -ne $lotus[2].samples[0] -or
    $null -ne $lotus[2].samples[1] -or $lotus[2].samples[2] -ne 0 -or $lotus[2].samples[3] -ne 207 -or
    $rates.Count -ne 3 -or $rates[0].samples[0] -ne 120 -or $rates[1].samples[0] -ne 135 -or $rates[2].samples[0] -ne 180) {
    throw 'Component clocks lost a start boundary or local speed'
}
$sequence = $messages[43].result.structuredContent
$staged = $sequence.review.component_timeline.rows
if ($sequence.id -ne 'light89' -or !$sequence.requires_preview -or $sequence.proposal -notlike 'ride-*' -or
    $sequence.metrics.source.particle_commands -ne 948 -or $sequence.review.layers.Count -ne 1 -or
    ($staged.timing.start -join ',') -ne '0,3,12' -or $null -ne $staged[1].samples[0] -or
    $staged[1].samples[1] -ne 5 -or $staged[1].samples[2] -ne 9) {
    throw 'Staged group sequence or single-copy clock override failed'
}
$fit = $messages[44].result.structuredContent.visual
if ($fit.metric -ne 'component_stagger' -or $fit.evidence -ne 'offline_estimate' -or !$fit.requires_visual_retest -or
    ($fit.trials.span -join ',') -ne '1,2,3,4,5,6' -or $fit.before.total -ne 948 -or $fit.after.total -ne 948 -or
    $fit.before.particles -ne 948 -or $fit.after.particles -ne 948 -or $fit.before.peak -ne 12 -or
    $fit.after.peak -gt $fit.before.peak -or $fit.after.requested -gt $fit.before.requested -or
    $fit.after.upper -gt $fit.before.upper -or $fit.after.stress -gt $fit.before.stress) {
    throw 'Stagger search lost a trial or increased an emission or lifetime budget'
}
$phaseRead = $messages[45].result.structuredContent
if ($phaseRead.phase.evidence -ne 'unmeasured' -or ($phaseRead.phase.ticks -join ',') -ne ($phaseProof.retest.ticks -join ',') -or
    ($phaseRead.phase.clock.candidate -join ',') -ne '225,231,234,240' -or
    ($phaseRead.phase.phase.reference -join ',') -ne '225,228,234' -or ($phaseRead.phase.phase.candidate -join ',') -ne '231,234,240' -or
    $phaseRead.phase_review.type -ne 'event' -or @($phaseRead.phase_review.attention | Where-Object { $_.mode -eq 'phase' }).Count -ne 5) {
    throw 'Same-clock and event-relative retest samples or measured phase conflicts differ'
}
Write-Output 'Verified component clocks, staged sequencing, bounded stagger search and event phase review'
$puff = $messages[37].result.structuredContent
$dual = $messages[38].result.structuredContent.fidelity
$shift = $messages[39].result.structuredContent
$ink = $messages[40].result.structuredContent
if ($puff.id -ne 'puff88' -or $puff.component_asset.format -ne 'mcfx-component-v1' -or
    $puff.component_asset.id -ne 'flower' -or $puff.components.Count -ne 1 -or
    ($puff.components[0].instances.instance.id -join ',') -ne 'mid,east') {
    throw 'Missing portable component, source or linked copies'
}
if ($dual.evidence -ne 'supplied_ledger' -or $dual.priority -ne 'balanced' -or
    $dual.history.Count -ne 9 -or $dual.attention.Count -ne 34 -or $dual.policy.status -ne 'blocked' -or
    ($dual.sequence -join ',') -ne 'A,B,A' -or ($dual.renderers -join ',') -ne 'vanilla,complementary') {
    throw 'Dual-renderer evidence and prioritized retest queue differ'
}
if ($shift.id -ne 'hl88_b' -or $shift.visual.metric -ne 'absolute_error_ticks' -or
    !$shift.visual.requires_visual_retest -or $shift.visual.before[0] -ne 6 -or
    $shift.visual.after[0] -ge 6 -or !$shift.requires_preview -or $shift.proposal -notlike 'ride-*' -or
    $ink.id -ne 'ink88' -or !$ink.requires_preview -or $ink.proposal -notlike 'ride-*' -or
    ($ink.review.components[0].instances[0].instance.tint -join ',') -ne '0.4,0.7,0.8') {
    throw 'Component proposal, instance override or event timing did not survive MCP review'
}
$hall = $messages[34].result.structuredContent
$air = $messages[35].result.structuredContent
$risk = $messages[36].result.structuredContent.risk
if ($hall.id -ne 'hall87' -or $hall.instances.Count -ne 9 -or $hall.unmatched.Count -ne 0 -or
    ($hall.modulators.id -join ',') -ne 'wind,ring' -or ($hall.modulators.clock -join ',') -ne 'global,local' -or
    $hall.modulators[0].speed -ne 0.06 -or ($hall.signals[0].samples.tick -join ',') -ne '123,183,225' -or
    @($hall.instances | Where-Object { !$_.active -or $_.clipped -or !$_.assigned -or $_.limit -ne $_.assigned }).Count) {
    throw 'Shared wind or local envelope did not produce nine active responses'
}
foreach ($i in 0..2) {
    $sample = $hall.signals[0].samples[$i]
    $target = @(0.682,0.782,0.682)[$i]
    if (@($hall.instances | Where-Object { $_.contact.tick -eq $sample.tick }).Count -ne 3 -or
        [Math]::Abs($sample.outputs[2 + $i * 3] - $target) -gt 0.000001) { throw 'Incorrect wind arrival' }
}
$fit = $air.visual.modulation
if ($air.id -ne 'air87' -or !$air.eligible -or !$air.requires_preview -or $air.proposal -notlike 'ride-*' -or
    $fit.id -ne 'breathe' -or $null -eq $fit.selected -or $fit.selected.error -ge $fit.original_error -or
    $fit.proof.checked -ne 120 -or $fit.proof.before_after.Count -ne 120 -or
    $fit.proof.guarded[1] -gt $fit.proof.guarded[0] -or @($fit.proof.before_after | Where-Object { $_.regression }).Count) {
    throw 'MCP shared modulation proposal did not preserve visual phases or lifetime margin'
}
$probe = $risk.ticks[105]
if ($risk.limit -ne 54 -or ($risk.observations.alive -join ',') -ne '55,46' -or
    $probe.observed -ne 55 -or $probe.margin -ne 3 -or $probe.guarded -ne 57 -or $probe.p95 -ne 43) {
    throw 'MCP lost a repeat measurement or changed the lifetime margin'
}
foreach ($name in $beforeHall.Keys) {
    if ((Get-FileHash -LiteralPath (Join-Path $demo "content\mcfx\$name.mcfx.json")).Hash -ne $beforeHall[$name]) {
        throw "Read-only modulation or risk study changed $name"
    }
}
Write-Output 'Verified shared wind, 120 phase comparisons and lifetime risk observations'
$motion = $messages[24].result.structuredContent
if ($motion.id -ne 'fly83_c' -or $motion.rides.Count -ne 1 -or $motion.cues.Count -ne 1 -or
    $motion.trajectories[0].id -ne 'flight' -or ($motion.trajectories[0].samples.tick -join ',') -ne '204,207,210' -or
    !$motion.cues[0].active -or $motion.cues[0].target -ne 'water' -or $motion.cues[0].start -ne 207) {
    throw 'Missing shared flight or water contact'
}
$bell = $messages[31].result.structuredContent
$heavier = $messages[32].result.structuredContent
$wet = $messages[33].result.structuredContent
$impact = $heavier.review.response_clips[0].params[0]
$search86 = $wet.visual.parameter
if ($bell.id -ne 'bell86' -or $bell.instances.Count -ne 9 -or $bell.unmatched.Count -ne 0 -or
    $bell.response_clips[0].id -ne 'chime' -or ($bell.response_clips[0].params.id -join ',') -ne 'impact,tempo' -or
    $bell.response_clips[0].params[0].source -ne 'horizontal' -or
    $heavier.proposal -notlike 'ride-*' -or !$heavier.requires_preview -or $heavier.revision -ne $bell.revision -or
    $impact.id -ne 'impact' -or $impact.overrides.k123 -ne 0.8 -or $impact.bindings.Count -ne 3 -or
    $null -ne $bell.response_clips[0].params[0].overrides.k123 -or
    (Get-FileHash -LiteralPath $bellSource).Hash -ne $beforeBell) {
    throw 'Missing clip parameter, staged occurrence override or unchanged source'
}
foreach ($voice in @(@('k123',0.55,1),@('k183',1.48,2),@('k225',0.90,1))) {
    $hits = @($bell.instances | Where-Object { $_.key -eq $voice[0] })
    $moved = @($heavier.review.instances | Where-Object { $_.key -eq $voice[0] })
    $force = if ($voice[0] -eq 'k123') { 0.8 } else { $voice[1] }
    if ($hits.Count -ne 3 -or $moved.Count -ne 3 -or
        @($hits | Where-Object { !$_.active -or $_.clipped -or [Math]::Abs($_.motion.values.impact - $voice[1]) -gt 0.000001 }).Count -or
        @($moved | Where-Object { [Math]::Abs($_.motion.values.impact - $force) -gt 0.000001 }).Count -or
        @($hits | Where-Object { $_.event -eq 'gleam' -and $_.motion.duration -eq $voice[2] }).Count -ne 1) {
        throw "Clip dynamics differ at $($voice[0])"
    }
}
if ($wet.id -ne 'shw86_c' -or $search86.param -ne 'rainfall' -or
    $search86.clip -ne 'pool' -or $search86.trials.Count -lt 1 -or $search86.protected.k183 -ne 'locked' -or
    $null -eq $search86.inputs.k183 -or $null -ne $search86.overrides.k183 -or
    @($search86.trials | Where-Object { $null -ne $_.values.k183 }).Count -ne 0 -or
    ($wet.visual.chosen -eq 'original' -and $null -ne $wet.proposal) -or
    ($wet.visual.chosen -eq 'parameter' -and $wet.proposal -notlike 'ride-*') -or
    $wet.visual.chosen -notin 'parameter','original') {
    throw 'Parameter optimization lost the protected middle contact or proposed an unauthorized change'
}
Write-Output 'Verified shared parameters, staged overrides, per-layer timing and protected parameter search'

$clipRead = $messages[28].result.structuredContent
$seq = $messages[29].result.structuredContent
$seqPlan = $messages[30].result.structuredContent
if ($clipRead.clip_asset.format -ne 'mcfx-response-clip-v1' -or
    ($clipRead.clip_asset.clip.events -join ',') -ne 'splash,foam,glint' -or
    $clipRead.clip_asset.clip.edits.Count -ne 0 -or
    ($seq.visual.windows.contact -join ',') -ne '123,183,225' -or
    !$seq.eligible -or $seq.visual.chosen -eq 'original' -or
    $seqPlan.format -ne 'mcfx-event-plan-v2' -or $seqPlan.ticks.Count -ne 12 -or
    $seqPlan.windows[0].Count -ne 3 -or $seqPlan.passes -ne 6) {
    throw 'Missing clip snapshot, rhythm candidate or targeted capture plan'
}
Write-Output 'Verified multi-layer motion clips, visual rhythm and sequence retest plans'
$repeat = $messages[25].result.structuredContent
if ($repeat.id -ne 'win84_c' -or ($repeat.instances.start -join ',') -ne '123,183,225' -or
    ($repeat.instances.occurrence -join ',') -ne '1,2,3' -or
    !$repeat.instances[1].locked -or $repeat.instances[1].key -ne 'k183' -or
    @($repeat.instances | Where-Object { !$_.active -or $_.target -ne 'water' -or $_.assigned -le 0 }).Count -ne 0 -or
    $repeat.sockets[0].id -ne 'splash' -or $repeat.sockets[0].points.Count -ne 3) {
    throw 'Missing motion socket, repeated contacts or locked middle ripple'
}
$eventProof = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\grading-0831.json') | ConvertFrom-Json
$choice = $messages[26].result.structuredContent
$visual = $choice.visual
$preferred = @($visual.candidates | Where-Object { $_.name -eq $eventProof.selected })
$original = @($visual.candidates | Where-Object { $_.name -eq 'original' })
if (!$choice.eligible -or !$choice.requires_preview -or $choice.proposal -notlike 'ride-*' -or
    $visual.selected -ne 'spread' -or $visual.selected -ne $eventProof.selected -or
    $visual.windows.contact -ne $eventProof.contact -or ($visual.windows.ticks -join ',') -ne ($eventProof.shots -join ',') -or
    $preferred.Count -ne 1 -or !$preferred[0].eligible -or $preferred[0].views.Count -ne 4 -or
    $original.Count -ne 1 -or $preferred[0].worst -le $original[0].worst -or
    $preferred[0].budget.total -ne 9138 -or $preferred[0].budget.peak -ne 45 -or $preferred[0].budget.upper -gt 488 -or
    @($visual.candidates | Where-Object { $_.name -eq 'delay' -and !$_.eligible -and $_.blocked -contains 'peak' }).Count -ne 1) {
    throw 'Event optimizer missed the approved capture window or budget guard'
}
$eventPlan = $messages[27].result.structuredContent
if ($eventPlan.format -ne 'mcfx-event-plan-v1' -or $eventPlan.id -ne 'pearl84' -or
    $eventPlan.renderer -ne 'complementary' -or ($eventPlan.views -join ',') -ne 'side,top' -or
    $eventPlan.passes -ne 6 -or ($eventPlan.order -join ',') -ne 'A,B,A' -or
    ($eventPlan.ticks -join ',') -ne '177,183,186' -or $eventPlan.windows.Count -ne 2 -or
    $eventPlan.plan_sha256 -notmatch '^[0-9a-f]{64}$' -or $null -ne $eventPlan.texts) {
    throw 'Incorrect targeted Observer plan for the second splash'
}
foreach ($i in 0,1) {
    $window = $eventPlan.windows[$i]
    $target = $eventPlan.target_ordinals[$i]
    if ($window.occurrence -ne 2 -or $window.contact -ne 183 -or $window.target -ne 'water' -or
        ($eventPlan.packets[$i] | Measure-Object -Sum).Sum -ne 9138 -or
        $target.Count -ne 320 -or $target[177].Count -ne 0 -or $target[183].Count -eq 0 -or
        $target[183].Count -ge $eventPlan.packets[$i][183]) {
        throw "Retest selected the wrong ripple or the entire frame in revision $i"
    }
}
Write-Output 'Verified ride sockets, event optimization and occurrence-specific Observer planning'
$look = $messages[19].result.structuredContent
$lamp = $messages[21].result.structuredContent
if ($lamp.trials.Count -ne 6 -or $lamp.guard_settings.backgrounds.Count -ne 2 -or
    @($lamp.trials | Where-Object { $_.scope -eq 'light' -and $_.style -eq 'pool' -and
        $_.lock_preserved -and $_.commands -eq 9138 -and $_.time_review.windows -gt 0 }).Count -ne 6) {
    throw 'Per-light grading or segmented comparison is missing'
}
$stack = $messages[22].result.structuredContent.color_score.lighting
$passing = @($stack.layers | Where-Object { $_.id -eq 'passing' })
$unified = $messages[23].result.structuredContent
$selectedTrial = @($unified.trials | Where-Object { $_.name -eq $gradeProof.choice })
if (!$stack.unified -or $passing.Count -ne 1 -or $passing[0].link.source -ne 'fly' -or
    $passing[0].layers -notcontains 'wood' -or $passing[0].link.delay -ne 2 -or
    $unified.trials.Count -ne 6 -or $selectedTrial.Count -ne 1 -or
    $selectedTrial[0].proposal -ne $unified.recommended -or !$selectedTrial[0].within_budget -or
    !$selectedTrial[0].lock_preserved -or $selectedTrial[0].input_sha256 -ne $gradeProof.candidate -or
    $selectedTrial[0].commands -ne 9138 -or $selectedTrial[0].peak -ne 45 -or
    $selectedTrial[0].sampling.output_recolored -ne $gradeProof.sampling.output_recolored -or
    $priorRows.Count -ne 4 -or @($priorRows | Where-Object { $_.sha256 -ne $gradeProof.packs[0] }).Count -or
    (Get-FileHash -LiteralPath $gradeSource).Hash -ne $gradeProof.original) {
    throw 'MCP light link or recorded colour candidate differs on Windows'
}
$grade = $messages[20].result.structuredContent
if ($look.library.look.asset.id -ne 'leaf' -or $look.color_score.assets.Count -ne 3 -or
    $look.library.revision -notmatch '^[0-9a-f]{64}$' -or $grade.trials.Count -ne 6 -or $grade.mode -ne 'color' -or
    @($grade.trials | Where-Object { $_.sampling.identical -and $_.sampling.resized -eq 0 -and
        $_.sampling.output_recolored -gt 0 -and $_.commands -eq 948 }).Count -ne 6) {
    throw 'Shared look or colour proposal check failed'
}
$petal = $messages[16].result.structuredContent
$tuning = $messages[17].result.structuredContent
$audience = $messages[18].result.structuredContent
if ($petal.layers[0].refine.locked -ne $true -or $petal.views.Count -ne 5 -or
    $tuning.trials.Count -ne 5 -or @($tuning.trials | Where-Object { $_.sampling.identical -eq $true }).Count -ne 5 -or
    $audience.dispatch.checks_per_cycle -ne 4748 -or $audience.current.matrix.Count -ne 4) {
    throw 'Appearance lock, projected views or vanilla audience analysis failed'
}
Write-Output 'Verified MCP appearance controls, five locked variants and the multiplayer runtime'
$gesture = $messages[13].result.structuredContent
$wind = $messages[14].result.structuredContent
$gust = $messages[15].result.structuredContent
if ($gesture.clip.id -ne 'breeze' -or $gesture.clip.field.kind -ne 'front' -or
    ($wind.trace.poses.tick -join ',') -ne '61,142,169' -or $wind.tick -ne 142 -or $wind.layers.Count -ne 9 -or $wind.layers[0].tip_samples[0].space -ne 'world' -or
    $gust.affected.Count -ne 9 -or $gust.metrics.source.particle_commands -ne 9138 -or
    $gust.review.layers[5].release_tick -ne 142 -or $gust.review.layers[8].release_tick -ne 164) {
    throw 'MCP motion, library or shared release assertions failed'
}
Write-Output 'Verified shared gestures, field measurements, extraction and event links via MCP'
$selection = $messages[4].result.structuredContent
$image = $messages[5].result.content[1]
$measured = $messages[6].result.structuredContent.metrics
$trials = $messages[7].result.structuredContent.variants
$history = $messages[8].result.structuredContent.trials
$feedback = $messages[9].result.structuredContent
if ($selection.tick -ne 254 -or $selection.layers.Count -ne 2 -or
    $image.mimeType -ne 'image/png' -or $image.data -notlike 'iVBORw0KGgo*' -or
    $measured.evidence -ne 'offline_estimate' -or $measured.layers[0].screen.active_ticks -lt 1 -or
    $trials.Count -ne 2 -or !$trials[0].requires_preview -or !$trials[1].requires_preview -or
    $history.Count -ne 4 -or $history[0].proposal -ne $trials[1].proposal -or
    (Get-FileHash -LiteralPath $captureSource).Hash -ne $beforeCapture -or
    (Get-FileHash -LiteralPath $lineSource).Hash -ne $beforeLine) {
    throw 'MCP screen proof, branch history or source mismatch'
}
if ($feedback.evidence -ne 'supplied_receipts' -or $feedback.id -ne 'yz93_c' -or $feedback.runs -ne 4 -or
    $feedback.expected_near_packets -ne 9138 -or $feedback.pack_sha256 -ne $captureHash -or
    $feedback.stalls -ne @($captureRows | ForEach-Object { $_.stalls }).Count -or
    $feedback.client_incidents -ne @($captureRows | ForEach-Object { $_.clientIncidents }).Count -or
    $feedback.packet_differences -ne 0 -or $feedback.archive_verified -ne $false) {
    throw 'MCP live receipt mismatch'
}
$search = $messages[10].result.structuredContent
$pick = @($search.variants | Where-Object { $_.proposal -eq $search.recommended })
if ($search.evidence -ne 'offline_estimate' -or ($search.ticks -join ',') -ne '250,258' -or
    $search.variants.Count -ne 3 -or !$search.recommended -or $pick.Count -ne 1 -or
    $search.ranked[0] -ne $search.recommended -or $search.observer_shortlist[0] -ne $search.recommended -or
    $search.observer_shortlist.Count -gt 2 -or !$pick[0].requires_preview -or
    $pick[0].summary.commands -ne 4546 -or $pick[0].summary.peak -ne 42 -or $pick[0].gap_delta -gt 1e-9) {
    throw 'MCP optimizer failed to rank a budget-neutral candidate for review'
}
$baseline = $search.baseline.continuity
$optimized = $pick[0].summary.continuity
if ($baseline.checkpoints.Count -ne 4 -or $optimized.checkpoints.Count -ne 4 -or
    $baseline.watched.vanished -lt 1 -or $baseline.watched.longest_px -lt 200 -or
    $optimized.watched.vanished -ne 0 -or $optimized.watched.longest_px -gt 120 -or
    $optimized.watched.missing_ticks -gt $baseline.watched.missing_ticks) {
    throw 'MCP optimized tail did not preserve both rapid checkpoints'
}
$plan = $messages[11].result.structuredContent
if ($plan.evidence -ne 'offline_plan' -or $plan.id -ne 'liu_a' -or $plan.passes -ne 72 -or
    ($plan.rotations -join ',') -ne 'ABC,BCA,CAB' -or $plan.items.Count -ne 3 -or
    ($plan.critical -join ',') -ne '250,258' -or $plan.proposals.Count -ne 2 -or
    @($plan.items | Where-Object { $_.near.particle_commands -ne 4546 -or $_.near.peak_sites -gt 42 }).Count -ne 0) {
    throw 'MCP failed to prepare a budget-neutral three-way Observer plan'
}
$detail = $messages[12].result.structuredContent
if ($detail.passes -ne 18 -or ($detail.views -join ',') -ne 'detail' -or
    $detail.plan_sha256 -eq $plan.plan_sha256 -or
    ($detail.items.packet_sha256 -join ',') -ne ($plan.items.packet_sha256 -join ',')) {
    throw 'Targeted plan did not narrow the camera set with identical packets'
}
Write-Output 'Verified MCP optimization, targeted Observer plans and four yz93_c receipts'

$zip = Join-Path $root 'publication\constellation-twins-smart-1.21.8.zip'
$report = Get-Content -Raw -Encoding UTF8 (Join-Path $root 'publication\report.json') | ConvertFrom-Json
$pack = & $cli publish --project $demo --scene twins_smart --revision $report.revision --out $zip --check | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or !$pack.checked -or $pack.load.particle_commands -ne 299168 -or $pack.load.estimated_heap_mib -ne 530 -or $pack.scenes[0].patterns.Count -ne 6) { throw 'Published game ZIP mismatch' }
Write-Output 'Selected scene, dependencies and retained heap verified'
}


Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class StudioGeometry {
    [StructLayout(LayoutKind.Sequential)]
    struct Rect { public int left, top, right, bottom; }
    [StructLayout(LayoutKind.Sequential)]
    struct MonitorInfo { public int size; public Rect screen, work; public uint flags; }
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr window, uint flags);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll", EntryPoint="GetMonitorInfoW")] static extern bool GetMonitorInfo(IntPtr monitor, ref MonitorInfo info);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr window);
    // MainWindowHandle can be winit's 14 x 14 thread-event window.
    private delegate bool Visitor(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Visitor visitor, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool IsHungAppWindow(IntPtr hwnd);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd,System.Text.StringBuilder text,int count);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool PostMessage(IntPtr hwnd,uint message,IntPtr w,IntPtr l);
    public static IntPtr Find(uint process) {
        IntPtr found=IntPtr.Zero;
        EnumWindows((hwnd,unused)=>{
            uint owner;
            Rect r;
            GetWindowThreadProcessId(hwnd, out owner);
            if (owner != process || !IsWindowVisible(hwnd) || !GetWindowRect(hwnd,out r)
                || r.right-r.left < 480 || r.bottom-r.top < 320) return true;
            var title=new System.Text.StringBuilder(128);
            GetWindowText(hwnd,title,title.Capacity);
            if (title.ToString() != "MCFX Studio") return true;
            found=hwnd;
            return false;
        },IntPtr.Zero);
        return found;
    }
    public static bool Responding(IntPtr hwnd) { return !IsHungAppWindow(hwnd); }
    public static bool PressF8(uint process, IntPtr hwnd) {
        // Target this test window only. Never send global keys to the current user.
        var key = new IntPtr(0x77);
        return hwnd != IntPtr.Zero && Find(process) == hwnd
            && PostMessage(hwnd,0x0100,key,new IntPtr(0x00420001))
            && PostMessage(hwnd,0x0101,key,new IntPtr(unchecked((int)0xC0420001)));
    }
    public static bool Close(uint process, IntPtr hwnd) {
        return hwnd != IntPtr.Zero && Find(process) == hwnd && PostMessage(hwnd,0x0010,IntPtr.Zero,IntPtr.Zero);
    }
    public static bool Centered(IntPtr window) {
        IntPtr prior = SetThreadDpiAwarenessContext(new IntPtr(-4));
        try {
            var info = new MonitorInfo { size=Marshal.SizeOf(typeof(MonitorInfo)) };
            Rect r;
            if (!GetWindowRect(window, out r) || !GetMonitorInfo(MonitorFromWindow(window,2),ref info))
                throw new Exception("Cannot read Studio window bounds");
            Rect w = info.work;
            int l = r.left-w.left, t = r.top-w.top, b = w.bottom-r.bottom, right = w.right-r.right;
            Console.WriteLine("DPI {0}, work [{1},{2},{3},{4}], window [{5},{6},{7},{8}], gaps L/T/R/B {9}/{10}/{11}/{12}",
                GetDpiForWindow(window), w.left,w.top,w.right,w.bottom,r.left,r.top,r.right,r.bottom,l,t,right,b);
            return l>=0 && right>=0 && t>=0 && b>=0 && Math.Abs(l-right)<=2 && Math.Abs(t-b)<=2;
        } finally {
            if (prior!=IntPtr.Zero) SetThreadDpiAwarenessContext(prior);
        }
    }
}
'@

# Test the actual GUI executable. A successful CLI run does not test the GUI CRT.
# Use a new private state directory so a real pending draft cannot affect this test.
$state = Join-Path ([IO.Path]::GetTempPath()) ('mcfx-studio-smoke-' + [guid]::NewGuid().ToString('N'))
$start = [Diagnostics.ProcessStartInfo]::new($studio)
$start.WorkingDirectory = $root
$start.UseShellExecute = $false
$start.EnvironmentVariables['LOCALAPPDATA'] = $state
$p = $null
$window = [IntPtr]::Zero
try {
    [void][IO.Directory]::CreateDirectory($state)
    $p = [Diagnostics.Process]::Start($start)
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 250
        $p.Refresh()
        if ($p.HasExited) { throw "Studio exited during startup ($($p.ExitCode))" }
        if ($timer.Elapsed.TotalSeconds -gt 30) { throw 'Studio window timeout' }
        $window = [StudioGeometry]::Find($p.Id)
    } until ($window -ne [IntPtr]::Zero)
    Start-Sleep -Seconds 4
    $p.Refresh()
    if ($p.HasExited -or [StudioGeometry]::Find($p.Id) -ne $window -or ![StudioGeometry]::Responding($window)) {
        throw 'Studio window stopped responding'
    }
    Write-Output "MCFX Studio responding (PID $($p.Id))"
    $centered = [StudioGeometry]::Centered($window)
    # History consumes the first close request. A missing F8 binding exits here.
    if (![StudioGeometry]::PressF8($p.Id,$window)) { throw 'Cannot send F8 to Studio' }
    Start-Sleep -Milliseconds 1200
    if (![StudioGeometry]::Close($p.Id,$window) -or $p.WaitForExit(1500) -or
        [StudioGeometry]::Find($p.Id) -ne $window -or ![StudioGeometry]::Responding($window)) {
        throw 'F8 history did not consume the first close request'
    }
    Write-Output 'F8 opened history and closing it returned to the editor'
    if (![StudioGeometry]::Close($p.Id,$window) -or !$p.WaitForExit(10000) -or $p.ExitCode -ne 0) {
        throw 'Studio did not exit cleanly'
    }
    if (!$centered) { throw 'Studio is outside the monitor work area or not centered' }
    Write-Output 'Studio closed normally'
} finally {
    if ($null -ne $p -and !$p.HasExited) {
        if ([StudioGeometry]::Close($p.Id,$window)) { [void]$p.WaitForExit(3000) }
    }
    if (($null -eq $p -or $p.HasExited) -and [IO.Directory]::Exists($state)) {
        [IO.Directory]::Delete($state, $true)
    }
    if ($null -ne $p) { $p.Dispose() }
}
