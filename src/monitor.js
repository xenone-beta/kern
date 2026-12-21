let demoTime = null;
function createMonitor() {
  const minute = 60000, day = 1440 * minute;
  const ranges = [3*minute,60*minute,day,7*day];
  const metrics = {
    cpu:["CPU","%"],gpu:["GPU","%"],ram:["RAM","%"],vram:["VRAM","%"],
    cpu_temp:["CPU °C"," °C"],gpu_temp:["GPU °C"," °C"],
    gpu_watts:["GPU W"," W"],gpu_fan:["Fan","%"],cpu_mhz:["MHz"," MHz"],fps:["FPS"," fps"]
  };
  const keys = Object.keys(metrics);
  const storage = tauri ? "kern.history.1" : "kern.demo.1";
  const recent = [], saved = tauri ? get(storage,[]) : [];
  const archive = Array.isArray(saved) ? saved.filter(r=>Array.isArray(r)&&r.length===keys.length+1) : [];
  let range=0, locale, now=Date.now(), hover=null, failed=false;
  let points=[], start, end;
  const ru=()=>lang==="ru";
  const fmt=(n,unit)=>Number.isFinite(n)?Math.round(n)+unit:"—";
  const time=t=>new Date(t).toLocaleTimeString(lang,{hour:"2-digit",minute:"2-digit",second:"2-digit"});
  const stamp=t=>range<2?time(t):new Date(t).toLocaleString(lang,{day:"2-digit",month:"short",hour:"2-digit",minute:"2-digit"});
  function save() {
    if(!tauri)return;
    try { localStorage.setItem(storage,JSON.stringify(archive)); failed=false }
    catch { failed=true }
  }
  window.addEventListener("pagehide",save);
  // One mean per minute and sensor. Missing samples never enter the divisor.
  function record(values) {
    recent.push([now,...values]);
    while(recent.length && recent[0][0]<now-ranges[0])recent.shift();
    const bucket=Math.floor(now/minute)*minute;
    while(archive.length && archive.at(-1)[0]>bucket)archive.pop();
    if(archive.at(-1)?.[0]!==bucket){
      while(archive.length && archive[0][0]<=bucket-7*day)archive.shift();
      archive.push([bucket,...values.map(()=>null)]);
    }
    const row=archive.at(-1);
    const fresh=row.slice(1).every(v=>v===null);
    values.forEach((v,i)=>{
      if(!Number.isFinite(v))return;
      const pair=row[i+1]??=[0,0];
      pair[0]+=v; pair[1]++;
    });
    if(fresh)save();
  }
  function tabs(id,labels,choose){
    $(id).replaceChildren(...labels.map((label,i)=>{
      const b=document.createElement("button");
      b.textContent=label;
      b.onclick=()=>{choose(i);hover=null;draw()};
      return b;
    }));
  }
  function translate(){
    locale=lang;
    $('[data-t="history"]').textContent=t("history");
    tabs("#ranges",ru()?["3 мин","1 ч","24 ч","7 дней"]:["3 min","1 h","24 h","7 days"],i=>range=i);
    tabs("#metrics",keys.map(k=>k==="gpu_fan"&&ru()?"Вент.":metrics[k][0]),i=>series=keys[i]);
    $("#sensors").replaceChildren(...["VRAM",ru()?"Частота CPU":"CPU clock",ru()?"Мощность GPU":"GPU power",ru()?"Вентилятор GPU":"GPU fan"].map(label=>{
      const d=document.createElement("div");
      d.innerHTML='<span class="label"></span><b></b>';
      d.firstChild.textContent=label;
      return d;
    }));
  }
  function tooltip(){
    const cursor=$("#plot .cursor");
    cursor.style.opacity=0;
    $("#tip").textContent=failed?(ru()?"Не удалось сохранить историю":"Could not save history"):"";
    if(hover==null||!points.length)return;
    const target=start+hover*(end-start);
    const p=points.reduce((a,b)=>Math.abs(a[0]-target)<Math.abs(b[0]-target)?a:b);
    if(Math.abs(p[0]-target)>Math.max((end-start)/45,range?minute:3000))return;
    cursor.style.left=(p[0]-start)/(end-start)*100+"%";
    cursor.style.opacity=.8;
    $("#tip").textContent=stamp(p[0])+" · "+metrics[series][0]+"  "+fmt(p[1],metrics[series][1]);
  }
  $("#plot").onmousemove=e=>{
    const rect=e.currentTarget.getBoundingClientRect();
    hover=(e.clientX-rect.left)/rect.width;tooltip();
  };
  $("#plot").onmouseleave=()=>{hover=null;tooltip()};
  function draw(){
    $$("#ranges button").forEach((b,i)=>b.classList.toggle("on",i===range));
    $$("#metrics button").forEach((b,i)=>b.classList.toggle("on",keys[i]===series));
    const col=keys.indexOf(series)+1, unit=metrics[series][1];
    end=range?Math.floor(now/minute)*minute:now;
    start=end-ranges[range];
    points=[];
    for(const row of range?archive:recent){
      if(row[0]<start||row[0]>end)continue;
      const v=row[col], y=range&&v?v[0]/v[1]:v;
      if(Number.isFinite(y))points.push([row[0],y]);
    }
    const vals=points.map(p=>p[1]), peak=Math.max(0,...vals);
    const ceiling=unit==="%"?100:Math.max(unit===" °C"?100:1,peak*1.08);
    // Keep gaps between sessions on the time axis.
    let line="",area="",first=null,prev=null,prevTime=null;
    function close(){
      if(first!==null)area+="L"+prev+" 100L"+first+" 100Z";
      first=null;
    }
    for(const [ts,v] of points){
      if(ts-prevTime>(range?minute:5000))close();
      prevTime=ts;
      const x=((ts-start)/(end-start)*100).toFixed(2);
      const y=(99-98*Math.min(1,v/ceiling)).toFixed(1);
      const seg=(first===null?"M":"L")+x+" "+y;
      line+=seg+(first===null?"h0.01":"");area+=seg;
      first??=x;prev=x;
    }
    close();
    $("#plot").style.setProperty("--ink",series==="vram"?"#87bbaa":series.includes("temp")?"#e39470":"var(--accent)");
    $("#plot .line").setAttribute("d",line);
    $("#plot .area").setAttribute("d",area);
    $("#startTime").textContent=stamp(start);$("#endTime").textContent=stamp(end);
    const mean=vals.reduce((s,v)=>s+v,0)/vals.length;
    $("#summary").textContent=!vals.length?(ru()?"Нет данных":"No data"):
      (range?(ru()?"По минутам · ":"1 min means · "):"")+
      (ru()?"Среднее ":"Avg ")+fmt(mean,unit)+(ru()?"  ·  Пик ":"  ·  Peak ")+fmt(peak,unit);
    tooltip();
  }
  return {update(s,push){
    if(locale!==lang)translate();
    const ratio=(u,n)=>Number.isFinite(u)&&n>0?100*u/n:null;
    const data={...s,ram:ratio(s.ram_used,s.ram_total),vram:ratio(s.vram_used,s.vram_total)};
    const live=[data.vram==null?"—":(s.vram_used/G).toFixed(1)+" / "+(s.vram_total/G).toFixed(1)+" GiB",
      fmt(s.cpu_mhz," MHz"),fmt(s.gpu_watts," W"),fmt(s.gpu_fan,"%")];
    $$("#sensors b").forEach((b,i)=>b.textContent=live[i]);
    if(push){now=demoTime??Date.now();record(keys.map(k=>data[k]))}
    draw();
  }};
}
