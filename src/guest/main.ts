import { createApp } from 'vue'
import App from './App.vue'
import '../shared/theme.css'
import { registerShellCache } from '../shared/reconnect'

createApp(App).mount('#app')
registerShellCache()
