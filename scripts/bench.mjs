import {spawn,execFileSync} from 'node:child_process'
import {readFileSync,statSync} from 'node:fs'
import {homedir} from 'node:os'
import {createHash} from 'node:crypto'
import {createReadStream} from 'node:fs'
import {once} from 'node:events'
const cases=JSON.parse(readFileSync('fixtures/cleanup.json'))
const dir=process.env.VOCALTYPE_MODELS || homedir()+'/Library/Application Support/com.ktamulonis.vocaltype'
const percentile=(v,q)=>[...v].sort((a,b)=>a-b)[Math.ceil(v.length*q)-1]
for(const row of readFileSync('models/cleanup.tsv','utf8').trim().split('\n')){
  const [size,,,bytes,hash]=row.split(' ')
  if(process.argv[2] && process.argv[2]!==size) continue
  const path=dir+'/Qwen3-'+size+'B-Q4_K_M.gguf'
  const sha=createHash('sha256')
  if(statSync(path).size!==Number(bytes)) throw Error('Bad model size')
  for await (const buf of createReadStream(path)) sha.update(buf)
  if(sha.digest('hex')!==hash) throw Error('Bad model hash')
  for(const device of ['cpu','metal']){
    const proc=spawn('target/native/vocal-clean',[path,device],{stdio:['pipe','pipe','ignore'],timeout:240000})
    const exit=once(proc,'exit')
    const stream=proc.stdout[Symbol.asyncIterator]()
    let buf=Buffer.alloc(0)
    async function read(n){
      while(n===undefined?buf.indexOf(10)<0:buf.length<n){
        const {value,done}=await stream.next()
        if(done) throw Error(device+' worker ended: '+(await exit)[0])
        buf=Buffer.concat([buf,value])
      }
      const end=n??buf.indexOf(10)
      const value=buf.subarray(0,end).toString()
      buf=buf.subarray(end+(n===undefined?1:0))
      return value
    }
    const [ready,load,initial]=(await read()).split(' ')
    if(ready!=='ready') throw Error('Worker not ready')
    const times=[],samples=[]
    let peak=0
    for(let i=0;i<=cases.length*3;i++){
      const [input,expected]=cases[i? (i-1)%cases.length:0]
      proc.stdin.write(input+'\n')
      const [len,ms,kib]=(await read()).split(' ').map(Number)
      const output=await read(len)
      times.push(ms)
      peak=Math.max(peak,kib)
      if(i>0 && i<=cases.length) samples.push({input,output,exact:output===expected})
    }
    const idleKiB=Number(execFileSync('ps',['-o','rss=','-p',String(proc.pid)]).toString().trim())
    proc.stdin.end()
    const [code]=await exit
    if(code!==0) throw Error('Worker failed')
    const first=times.shift()
    console.log(JSON.stringify({size,device,loadMs:+load,initialPeakKiB:+initial,firstMs:first,warmMedianMs:percentile(times,.5),warmP95Ms:percentile(times,.95),peakKiB:peak,idleKiB,exact:samples.filter(s=>s.exact).length,samples,times}))
  }
}
