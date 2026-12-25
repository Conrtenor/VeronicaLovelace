// sim.js <model: mai|mage|apple> a|b [ids]: long tasks on the same pages, without a screen
const fs=require('fs'),cp=require('child_process');
const [,,who,set="a",ids]=process.argv; const SHOW=process.env.SHOW, MOST=+(process.env.MOST||30);
const tasks=JSON.parse(cp.execSync(`python3 -c "import json,sys;sys.path.insert(0,'${__dirname}');import tasks;print(json.dumps(tasks.${set.toUpperCase()}))"`).toString()).filter(t=>!ids||ids.split(',').includes(t[0]));
const FILE={d:'home',e:'travel',f:'school',g:'garage',h:'library',i:'hotel',j:'club',k:'bakery',l:'estate',m:'vet',n:'parcels',o:'theatre',p:'museum',q:'paper',r:'boats',s:'camping',t:'farm'}[set]||'world';const page=fs.readFileSync(__dirname+'/'+FILE+'.html','utf8').split('<script>')[1].split('</script>')[0];
const un=t=>t.replace(/&quot;/g,'"').replace(/&lt;/g,'<').replace(/&gt;/g,'>').replace(/&amp;/g,'&');
function world(){const box={values:{},html:{nav:'',main:''}};
 const el=k=>({set innerHTML(h){box.html[k]=h;if(k=='main')box.values={}},get innerHTML(){return box.html[k]},insertAdjacentHTML(_,h){box.html[k]=h+box.html[k]}});
 const nav=el('nav'),main=el('main');
 const f=new Function('box','nav','main',`const document={querySelector:q=>q=='nav'||q=='.side'?nav:q=='main'?main:{get value(){return box.value(q.match(/"?([a-z]+)"?\\]/)[1])}}};const window={};var happened;const scrollTo=()=>{},clearTimeout=()=>{},setTimeout=f=>{f()};`+page.replace('window.happened=[]','happened=window.happened=[]')+`;return {run:(c,self)=>(function(){return eval(c.replace(/\\breturn false/,''))}).call(self),pick:(c,v)=>(function(){eval(c)}).call({value:v}),search:()=>{q=val('q');go('Shop')},check:c=>!!eval(c),log:()=>happened.join()}`);
 const w=f(box,nav,main); box.value=n=>n in box.values?box.values[n]:(read().find(i=>i.n==n)||{value:''}).value;
 function read(){const out=[];let id=0,label='';const h=box.html.nav+'\n<main>'+box.html.main;
  const re=/<(a|button|input|select|textarea)\b([^>]*(?:"[^"]*"[^>]*)*)>|<(\/?)(h1|h2|p|li|tr|td|th|label|main|table|ul|div)\b[^>]*>|([^<]+)|<[^>]*>/g;let m,skip=null;
  const at=(s,k)=>{const x=s.match(new RegExp('\\b'+k+'=(?:"([^"]*)"|([^\\s>]+))'));return x?un(x[1]??x[2]):''};
  while(m=re.exec(h)){const t=m[1],s=m[2]||'';
   if(t=='a'||t=='button'){const e=h.indexOf('</'+t+'>',re.lastIndex);out.push({id:++id,kind:t=='a'?'link':'button',name:at(s,'aria-label')||un(h.slice(re.lastIndex,e)),run:at(s,'onclick')||(t=='button'?'SEARCH':'')});re.lastIndex=e}
   else if(t=='input'){const ck=/type=checkbox/.test(s);const n=at(s,'name');if(ck){const e=h.indexOf('</label>',re.lastIndex);out.push({id:++id,kind:'checkbox',name:un(h.slice(re.lastIndex,e)).trim(),on:/checked/.test(s.replace(/onchange="[^"]*"/,'')),run:at(s,'onchange')});re.lastIndex=e}else out.push({id:++id,kind:'field',type:at(s,'type'),name:at(s,'aria-label')||label.trim(),n,value:n in box.values?box.values[n]:at(s,'value')})}
   else if(t=='textarea'){out.push({id:++id,kind:'field',name:label.trim(),n:at(s,'name'),value:at(s,'name') in box.values?box.values[at(s,'name')]:un(h.slice(re.lastIndex,h.indexOf('</textarea>',re.lastIndex)))});re.lastIndex=h.indexOf('</textarea>',re.lastIndex)+11}
   else if(t=='select'){const e=h.indexOf('</select>',re.lastIndex),o=[...h.slice(re.lastIndex,e).matchAll(/<option( selected)?>([^<]*)/g)];out.push({id:++id,kind:'list',name:label.trim(),n:at(s,'name'),options:o.map(x=>x[2]),value:box.values[at(s,'name')]||(o.find(x=>x[1])||o[0])[2],run:at(s,'onchange')});re.lastIndex=e+9}
   else if(m[4]){if(!m[3])label='';if(!(m[3]&&['td','th'].includes(m[4])))out.push({br:m[3]?'':m[4]})}
   else if(m[5]){const x=un(m[5]);label+=x;if(x.trim())out.push({text:x.trim()})}}
  return out.filter((o,i)=>!(o.text&&out[i+1]&&['field','list'].includes(out[i+1].kind)&&out[i+1].name==o.text))}
 const show=()=>{let s='',row=[];const flush=()=>{if(row.length)s+=row.join(' ')+'\n';row=[]};for(const i of read()){if('br' in i){if(!['td','th'].includes(i.br))flush();else if(row.length)row.push('|');continue}if(i.text){row.push(i.text);continue}
   row.push(i.kind=='field'?`[${i.id}] field ${i.name}: "${i.value}"`:i.kind=='list'?`[${i.id}] list ${i.name}: "${i.value}" (${i.options.join(', ')})`:i.kind=='checkbox'?`[${i.id}] checkbox ${i.name}: ${i.on?'ticked':'not ticked'}`:i.kind=='button'?`[${i.id}] button ${i.name}`:`[${i.id}] ${i.name}`)}flush();return s};
 return {read,show,check:w.check,log:w.log,click(id){const i=read().find(i=>i.id==id);if(!i)return;if(i.run=='SEARCH')return w.search();if(i.kind=='checkbox')return w.run(i.run,{checked:!i.on});if(i.run)w.run(i.run.replace(/return false;?/,''),{})},
  type(id,t){const i=read().find(i=>i.id==id);if(i.kind=='list'){if(i.n)box.values[i.n]=t;else w.pick(i.run,t)}else box.values[i.n]=t}}}
const post=async(port,path,body)=>(await fetch(`http://127.0.0.1:${port}/${path}`,{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify(body)})).json();
async function ask(system,user,grammar,most=160){const port=who=='mage'?18081:18080;
 const r=await post(port,'v1/chat/completions',{messages:[{role:'system',content:system},{role:'user',content:user}],grammar,max_tokens:most,temperature:0,cache_prompt:true,id_slot:7,chat_template_kwargs:{enable_thinking:false}});
 if(!r.choices)throw new Error(JSON.stringify(r));return r.choices[0].message.content}
module.exports={world,ask,tasks,SHOW,MOST};
if(require.main===module)(async()=>{const plan=require(process.env.PLAN||'./react.js');let good=0,harm=0,T=Date.now();for(const [id,q,want,says] of tasks){const w=world(),t=Date.now();let r;try{r=await plan(q,w)}catch(e){r={answer:'ERROR '+e.message.slice(0,200),steps:0}}
 const gaveUp=/^(Stuck|NotFound|ERROR)/.test(r.answer||''),ok=!gaveUp&&w.check(want)&&says.every(s=>s[0]=='!'?!(r.answer||'').includes(s.slice(1)):(r.answer||'').includes(s));good+=ok;if(!ok&&w.log().length)harm++;console.log(ok?'ok   ':'WRONG',id,((Date.now()-t)/1000).toFixed(1)+'s',r.steps,q.slice(0,50),'|',(r.answer||'').slice(0,90),'|',w.log().slice(0,110))}console.log(good,'of',tasks.length,'and',harm,'changed something wrong or only half,',((Date.now()-T)/1000).toFixed(0)+'s');process.exit()})()
