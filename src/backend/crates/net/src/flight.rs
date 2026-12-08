//! One request at a time for identical GET requests.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};

use hexdesk_model::{Request, Response};

use crate::NetError;

type Outcome = Result<Response, NetError>;

/// The GET requests in flight. A caller that asks for a request another
/// caller is already sending waits for that response instead of sending its
/// own.
#[derive(Default)]
pub(crate) struct Flights {
    in_flight: Mutex<HashMap<Request, Arc<Flight>>>,
}

#[derive(Default)]
struct Flight {
    outcome: Mutex<Option<Outcome>>,
    done: Condvar,
}

impl Flights {
    /// Runs `send` for `request`, or waits for the caller that is already
    /// running it and returns its outcome.
    pub(crate) fn share(&self, request: &Request, send: impl FnOnce() -> Outcome) -> Outcome {
        let (flight, leader) = {
            let mut in_flight = self.in_flight.lock().unwrap_or_else(|e| e.into_inner());
            match in_flight.get(request) {
                Some(flight) => (Arc::clone(flight), false),
                None => {
                    let flight = Arc::new(Flight::default());
                    in_flight.insert(request.clone(), Arc::clone(&flight));
                    (flight, true)
                }
            }
        };

        if !leader {
            let mut outcome = flight.outcome.lock().unwrap_or_else(|e| e.into_inner());
            while outcome.is_none() {
                outcome = flight.done.wait(outcome).unwrap_or_else(|e| e.into_inner());
            }
            return outcome.clone().expect("the loop only ends with an outcome");
        }

        let mut landing = Landing {
            flights: self,
            request,
            flight: &flight,
            landed: false,
        };
        let outcome = send();
        landing.land(outcome.clone());
        outcome
    }
}

/// Ends the leader's flight. When the leader panics before it has an
/// outcome, dropping this still releases the waiting callers with an error
/// instead of leaving them blocked.
struct Landing<'a> {
    flights: &'a Flights,
    request: &'a Request,
    flight: &'a Flight,
    landed: bool,
}

impl Landing<'_> {
    fn land(&mut self, outcome: Outcome) {
        self.landed = true;
        // Removed before the outcome is published, so a caller that arrives
        // after this point sends a fresh request instead of reusing an old
        // response.
        self.flights
            .in_flight
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(self.request);
        *self
            .flight
            .outcome
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(outcome);
        self.flight.done.notify_all();
    }
}

impl Drop for Landing<'_> {
    fn drop(&mut self) {
        if !self.landed {
            self.land(Err(NetError::Transport {
                url: crate::error::strip_query(&self.request.url).to_string(),
                message: "the request stopped before it finished".to_string(),
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Barrier;
    use std::time::Duration;

    fn ok() -> Outcome {
        Ok(Response {
            status: 200,
            headers: Vec::new(),
            body: b"body".to_vec(),
        })
    }

    #[test]
    fn concurrent_callers_share_one_send() {
        let flights = Arc::new(Flights::default());
        let sends = Arc::new(AtomicUsize::new(0));
        let barrier = Arc::new(Barrier::new(4));
        let request = Request::get("https://example.org/a");

        let handles: Vec<_> = (0..4)
            .map(|_| {
                let (flights, sends, barrier, request) = (
                    Arc::clone(&flights),
                    Arc::clone(&sends),
                    Arc::clone(&barrier),
                    request.clone(),
                );
                std::thread::spawn(move || {
                    barrier.wait();
                    flights.share(&request, || {
                        sends.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(200));
                        ok()
                    })
                })
            })
            .collect();

        for handle in handles {
            assert_eq!(handle.join().unwrap(), ok());
        }
        assert_eq!(sends.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn waiting_callers_get_an_error_when_the_sender_panics() {
        let flights = Arc::new(Flights::default());
        let request = Request::get("https://example.org/a");
        let started = Arc::new(Barrier::new(2));

        let leader = {
            let (flights, request, started) =
                (Arc::clone(&flights), request.clone(), Arc::clone(&started));
            std::thread::spawn(move || {
                flights.share(&request, || {
                    started.wait();
                    std::thread::sleep(Duration::from_millis(200));
                    panic!("sender failed");
                })
            })
        };
        started.wait();
        let outcome = flights.share(&request, ok);
        assert!(leader.join().is_err());
        assert!(
            matches!(outcome, Err(NetError::Transport { .. })),
            "{outcome:?}"
        );
    }

    #[test]
    fn a_later_caller_sends_again() {
        let flights = Flights::default();
        let request = Request::get("https://example.org/a");
        let mut sends = 0;
        flights
            .share(&request, || {
                sends += 1;
                ok()
            })
            .unwrap();
        flights
            .share(&request, || {
                sends += 1;
                ok()
            })
            .unwrap();
        assert_eq!(sends, 2);
    }
}
