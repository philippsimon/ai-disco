import { createApp } from 'vue'
import App from './App.vue'
import '../shared/theme.css'
import { installTooltips } from '../shared/tooltip'

createApp(App).mount('#app')
installTooltips()
