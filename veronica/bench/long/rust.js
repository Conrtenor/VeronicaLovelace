// The same tasks, but carried out by Veronica's own code (crates/enchant-core/src/task/long).
const cp=require('child_process'),rl=require('readline'),{SHOW}=require('./sim.js'),{lines}=require('./agent.js'),root=__dirname+'/../../';
let p,answer;
function start(){p=cp.spawn(root+'target/release/examples/long',[process.env.READER||root+'dist/Veronica.app/Contents/MacOS/veronica-reader'],{stdio:['pipe','pipe',SHOW?'inherit':'ignore']});rl.createInterface({input:p.stdout}).on('line',l=>answer(JSON.parse(l)));p.on('exit',c=>answer({done:'ENDED '+c}))}
module.exports=(q,w)=>new Promise(ok=>{if(!p)start();let steps=0;const send=x=>p.stdin.write(JSON.stringify(x)+'\n');
 answer=m=>{if('done' in m)return ok({answer:m.done,steps});if(m.see){const rows=lines(w);return send({rows:rows.map(r=>({raw:r.raw,ids:r.ids,nav:r.nav})),things:w.read().filter(i=>i.id).map(({run,...i})=>i)})}
  steps++;if(m.press){if(SHOW)console.log('       press',w.read().find(i=>i.id==m.press)?.name);w.click(m.press)}else{if(SHOW)console.log('       write',m.text);w.type(m.write,m.text)}send({})};p.stdin.write(q+'\n')});
