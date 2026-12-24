// Only load the installed helper's translation module. No browser credentials or HTTP listener.
import {createInterface} from 'node:readline';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';
const send = obj => process.stdout.write(JSON.stringify(obj)+'\n');
const lines = createInterface({input:process.stdin, crlfDelay:Infinity});
for await (const line of lines) {
  try {
    const request = JSON.parse(line);
    const engine = await import(pathToFileURL(join(process.argv[2],'hy','engine.mjs')));
    if(request.action === 'prepare') {
      send({status:await engine.prepare(send), done:true});
    } else if(request.action === 'translate') {
      const value = await engine.translate(request);
      if(!value) throw Error('模型未返回译文');
      send({result:value, done:true});
    } else throw Error('未知操作');
  } catch(e) {
    send({error:e.code === 'ERR_MODULE_NOT_FOUND' ? '请先安装 Chrome 本地助手及其混元组件' : e.message,done:true});
    // A rejected load promise is cached by the browser engine. Reset this process on failure.
    process.exitCode=1;
    break;
  }
}
