// Offline only. Each socket is an independent Java 1.21.8 viewer of the
// disposable loopback world. No rendering or timing claims from this process.
const {createBot} = require('mineflayer')
const {createHash} = require('node:crypto')
const readline = require('node:readline')
const viewers = ['MCFXNear', 'MCFXMid', 'MCFXFar', 'MCFXOut']
let ready = 0, armed = false, length = 0, finished = 0
function empty () {
  return {ticks: [], packets: 0, requests: 0, decoded: 0, wire: 0, frames: 0,
    sha: createHash('sha256')}
}
let data = viewers.map(empty)
const bots = viewers.map((username, i) => {
  const bot = createBot({version:'1.21.8', username, auth:'offline', host:'127.0.0.1',
    port: Number(process.argv[2]), physicsEnabled:false, hideErrors:false})
  const client = bot._client
  bot.once('spawn', () => {
    if (client.compressionThreshold !== 256) throw Error('unexpected compression threshold')
    // Count real frames after VarInt splitting, before decompression. ID 0x29
    // in this version. Small particle packets have compression flag zero.
    // Both their length prefix and compression flag occupy exactly one byte.
    client.splitter.prependListener('data', buf => {
      if (!armed || buf[0] !== 0 || buf[1] !== 0x29) return
      if (buf.length >= 128) throw Error('unsupported multi-byte length')
      data[i].wire += buf.length + 1
      data[i].frames++
    })
    if (++ready === viewers.length) console.log('READY')
  })
  bot.on('error', e => { console.error(username, e.message); process.exit(2) })
  bot.on('kicked', () => { console.error(username, 'kicked'); process.exit(2) })
  client.on('packet', (p, meta, body) => {
    if (!armed) return
    const d = data[i]
    if (meta.name === 'world_particles') {
      d.packets++
      d.requests += Math.max(1, p.amount)
      d.decoded += body.length
      d.sha.update(body)
    }
    if (meta.name === 'action_bar') {
      d.ticks.push(d.packets)
      d.packets = 0
      if (d.ticks.length !== length || ++finished !== viewers.length) return
      armed = false
      for (const row of data) {
        const count = row.ticks.reduce((a, b) => a + b, 0)
        if (row.frames !== count || row.wire !== row.decoded + 2 * count) throw Error('incomplete wire accounting')
        row.sha = row.sha.digest('hex')
      }
      console.log('RESULT ' + JSON.stringify(data))
    }
  })
  return bot
})
readline.createInterface({input:process.stdin}).on('line', text => {
  if (text === 'STOP') { bots.forEach(b => b.quit()); process.exit(0) }
  if (armed) throw Error('overlapping measurement')
  data = viewers.map(empty)
  length = Number(text)
  finished = 0
  armed = true
  console.log('ARMED')
})
