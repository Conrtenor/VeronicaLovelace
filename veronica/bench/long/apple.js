const cp=require('child_process'),rl=require('readline');let p,n=0;const w={};
function start(){p=cp.spawn(__dirname+'/apple/apple');rl.createInterface({input:p.stdout}).on('line',l=>{const r=JSON.parse(l);(w[r.id]||console.log)(r)})}
module.exports=(system,user,props,most)=>new Promise((ok,no)=>{if(!p)start();const id=++n;w[id]=r=>{delete w[id];if(!Object.keys(w).length)p.unref(),p.stdout.unref?.();r.json?ok(JSON.parse(r.json)):no(new Error(r.failed))};p.ref();p.stdout.ref?.();p.stdin.write(JSON.stringify({id,system,user,props,most})+'\n')});
