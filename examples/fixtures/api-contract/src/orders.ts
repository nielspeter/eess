import { api } from './client'

export const listOrders = (page: number) => api.get(`/orders?status=open&page=${page}`)
export const placeOrder = (items: string[]) => api.post('/orders', { items })
export const oneOrder = (id: string) => api.get(`/orders/${id}`)
export const addNote = (id: string, text: string) => api.post(`/orders/${id}/notes`, { text })
export const stockLevels = () => api.get('/stock/levels')
