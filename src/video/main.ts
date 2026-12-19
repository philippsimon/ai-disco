import { createApp } from 'vue'
import App from './App.vue'
import Preview from './Preview.vue'

// video.html?screen=<id>&key=… is one screen; ?preview&key=… shows all screens scaled.
const preview = new URLSearchParams(location.search).has('preview')
createApp(preview ? Preview : App).mount('#app')
