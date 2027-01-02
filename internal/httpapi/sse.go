package httpapi

import (
	"encoding/json"
	"fmt"
	"net/http"
	"sync"
)

type sseEvent struct {
	name string
	data string
}

// EventBroker distributes live Server-Sent Events (version updates, scan progress, disk state).
type EventBroker struct {
	mu      sync.Mutex
	closed  bool
	clients map[chan sseEvent]struct{}
}

// NewEventBroker constructs a thread-safe SSE broker.
func NewEventBroker() *EventBroker {
	return &EventBroker{
		clients: make(map[chan sseEvent]struct{}),
	}
}

// Publish sends an event to all connected SSE subscribers without blocking slow clients.
func (b *EventBroker) Publish(name string, payload any) {
	raw, err := json.Marshal(payload)
	if err != nil {
		return
	}
	ev := sseEvent{name: name, data: string(raw)}
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.closed {
		return
	}
	for ch := range b.clients {
		select {
		case ch <- ev:
		default:
		}
	}
}

// Close closes every subscriber channel so active SSE handlers terminate cleanly on shutdown.
func (b *EventBroker) Close() {
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.closed {
		return
	}
	b.closed = true
	for ch := range b.clients {
		close(ch)
		delete(b.clients, ch)
	}
}

func (b *EventBroker) subscribe() (chan sseEvent, bool) {
	ch := make(chan sseEvent, 16)
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.closed {
		return nil, false
	}
	b.clients[ch] = struct{}{}
	return ch, true
}

func (b *EventBroker) unsubscribe(ch chan sseEvent) {
	b.mu.Lock()
	defer b.mu.Unlock()
	if _, ok := b.clients[ch]; ok {
		delete(b.clients, ch)
		close(ch)
	}
}

func (b *EventBroker) handleStream(w http.ResponseWriter, r *http.Request) {
	flusher, ok := w.(http.Flusher)
	if !ok {
		writeJSONError(w, http.StatusInternalServerError, "streaming_unsupported", "Streaming SSE non supportato")
		return
	}
	ch, ok := b.subscribe()
	if !ok {
		w.WriteHeader(http.StatusServiceUnavailable)
		return
	}
	defer b.unsubscribe(ch)

	w.Header().Set("Content-Type", "text/event-stream")
	w.Header().Set("Cache-Control", "no-cache")
	w.Header().Set("Connection", "keep-alive")
	if _, err := fmt.Fprint(w, "event: ready\ndata: {\"ok\":true}\n\n"); err != nil {
		return
	}
	flusher.Flush()

	ctx := r.Context()
	for {
		select {
		case <-ctx.Done():
			return
		case ev, open := <-ch:
			if !open {
				return
			}
			if _, err := fmt.Fprintf(w, "event: %s\ndata: %s\n\n", ev.name, ev.data); err != nil {
				return
			}
			flusher.Flush()
		}
	}
}
