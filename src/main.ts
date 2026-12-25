import {Application, Controller} from "@hotwired/stimulus"
import {invoke} from "@tauri-apps/api/core"
import "./style.css"

interface Status {
  phase: "Idle"|"Loading"|"Recording"|"Starting"|"Stopping"|"Processing"|"Cancelled"|"Unavailable"
  result:string
  original:boolean
  cleanup:string
  note:string
  message:string
  mic:boolean
  access:boolean
  shortcuts:boolean
  preview:boolean
}
const get=(id:string)=>document.getElementById(id)!
const button=(id:string)=>get(id) as HTMLButtonElement
class Studio extends Controller {
  timer?:number
  connect(){void this.refresh()}
  disconnect(){clearTimeout(this.timer)}
  async choose(event:Event){
    await invoke("action",{name:(event.currentTarget as HTMLSelectElement).value})
  }
  async send(event:Event){
    await invoke("action",{name:(event.currentTarget as HTMLElement).id})
  }
  async refresh(){
    try {
      const s=await invoke<Status>("status")
      get("status").textContent=s.message
      get("note").textContent=s.note
      get("mode").textContent=s.cleanup?"Clean · Offline":"Raw · Offline"
      const mode=get("cleanup") as HTMLSelectElement
      mode.disabled=s.phase!=="Idle"
      mode.value=s.cleanup==="4"?"balanced":s.cleanup==="1.7"?"light":"raw"
      get("restore").hidden=!s.original
      button("record").disabled=!s.mic || !["Idle","Recording"].includes(s.phase)
      button("record").textContent=s.phase==="Recording"?"Stop recording":"Record a preview"
      button("cancel").disabled=!["Recording","Starting","Processing","Stopping"].includes(s.phase)
      get("conflict").hidden=s.shortcuts
      get("permission").hidden=s.access
      const preview=get("preview") as HTMLInputElement
      preview.checked=s.preview
      preview.disabled=s.phase!=="Idle"
      for(const [key,name] of [["mic","Microphone"],["access","Accessibility"]] as const){
        button(key).disabled=s[key]
        button(key).textContent=s[key]?name+" ✓":"Allow "+name.toLowerCase()
      }
      get("review").hidden=!s.result && !s.original
      button("copy").hidden=!s.result
      const area=document.querySelector("textarea")!
      area.hidden=!s.result
      if(area.value!==s.result){
        area.value=s.result
        if(s.result) get("review").scrollIntoView({block:"nearest"})
      }
    } catch {get("status").textContent="Cannot reach the local engine."}
    this.timer=window.setTimeout(()=>this.refresh(),300)
  }
}
Application.start().register("studio",Studio)
