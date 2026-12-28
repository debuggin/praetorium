import { lay, type Asked } from './layout.ts'

onmessage = (message: MessageEvent<Asked & { n: number }>) => {
  postMessage({ n: message.data.n, laid: lay(message.data) })
}
