#lang racket

(require "../common.rkt"
         "../errors.rkt"
         "types.rkt"
         "syntax.rkt"
         "sugar.rkt")

(provide *rules*
         *simplify-rules*
         *fp-safe-simplify-rules*
         (struct-out rule))

(module+ internals
  (provide define-ruleset
           define-ruleset*
           register-ruleset!
           *rulesets*))

(define *rulesets* (make-parameter '()))

(define *rules* (make-parameter '()))

(define *simplify-rules* (make-parameter '()))

(define *fp-safe-simplify-rules* (make-parameter '()))

(define (update-rules rules groups)
  (when (ormap (curry flag-set? 'rules) groups)
    (*rules* (append (*rules*) rules))
    (when (set-member? groups 'simplify)
      (*simplify-rules* (append (*simplify-rules*) rules))
      (when (set-member? groups 'fp-safe)
        (*fp-safe-simplify-rules* (append (*fp-safe-simplify-rules*) rules))))))

(struct rule (name input output itypes otype)
  #:methods gen:custom-write
  ((define (write-proc rule port mode)
     (fprintf port "#<rule ~a>" (rule-name rule)))))

(define (rule-ops-supported? rule)
  (define (ops-in-expr expr)
    (cond
      [(list? expr)
       (and (impl-exists? (car expr))
            (for/and ([subexpr (cdr expr)])
              (ops-in-expr subexpr)))]
      [else true]))
  (ops-in-expr (rule-output rule)))

(register-reset #:priority 10
                (λ ()
                  (*rulesets* (for/list ([ruleset (*rulesets*)])
                                (match-define (list rules groups types) ruleset)
                                (list (filter rule-ops-supported? rules) groups types)))))

(define-values (type-of-rule repr-of-rule)
  (let ()
    (define ((type/repr-of-rule get-info name) input output ctx)
      (let loop ([input input]
                 [output output])
        (cond
          [(list? input)
           (if (equal? (car input) 'if)
               (loop (caddr input) output)
               (get-info (car input) 'otype))]
          [(list? output)
           (if (equal? (car output) 'if)
               (loop input (caddr output))
               (get-info (car output) 'otype))]
          [(symbol? input) (dict-ref ctx input)]
          [(symbol? output) (dict-ref ctx output)]
          [else (error name "could not compute type of rule ~a -> ~a" input output)])))
    (values (type/repr-of-rule real-operator-info 'type-of-rule)
            (type/repr-of-rule operator-info 'repr-of-rule))))

(define (register-ruleset! name groups var-ctx rules)
  (define rules*
    (for/list ([r rules])
      (match-define (list rname input output) r)
      (rule rname input output var-ctx (repr-of-rule input output var-ctx))))
  (*rulesets* (cons (list rules* groups var-ctx) (*rulesets*)))
  (update-rules rules* groups))

(define-syntax define-ruleset
  (syntax-rules ()
    [(define-ruleset name groups (rname input output) ...)
     (define-ruleset name groups #:type () (rname input output) ...)]
    [(define-ruleset name groups #:type ((var type) ...) (rname input output) ...)
     (register-ruleset! 'name
                        'groups
                        `((var . ,(get-representation 'type)) ...)
                        '((rname input output) ...))]))

(define (register-ruleset*! name groups var-ctx rules)
  (define rules*
    (for/list ([ru (in-list rules)])
      (match-define (list rname input output) ru)
      (rule rname input output var-ctx (type-of-rule input output var-ctx))))
  (*rulesets* (cons (list rules* groups var-ctx) (*rulesets*)))
  (update-rules rules* groups))

(define-syntax define-ruleset*
  (syntax-rules ()
    [(define-ruleset* name groups (rname input output) ...)
     (define-ruleset* name groups #:type () (rname input output) ...)]
    [(define-ruleset* name groups #:type ((var type) ...) (rname input output) ...)
     (register-ruleset*! 'name 'groups `((var . type) ...) '((rname input output) ...))]))

(define-ruleset* rational_best
                 (arithmetic)
                 #:type ((a real) (c real) (b real))
                 (rational_best-1 a (* a 1))
                 (rational_best-2 a (- a 0))
                 (rational_best-3 a (+ a 0))
                 (rational_best-4 a (/ a 1)))

(define-ruleset* rational_best-simplify
                 (simplify arithmetic)
                 #:type ((a real) (c real) (b real))
                 (rational_best-simplify-1 (* a (* b c)) (* b (* a c)))
                 (rational_best-simplify-2 (* b (* a c)) (* a (* b c)))
                 (rational_best-simplify-3 (- a (- b c)) (- c (- b a)))
                 (rational_best-simplify-4 (- c (- b a)) (- a (- b c)))
                 (rational_best-simplify-5 (- (- a b) c) (- (- a c) b))
                 (rational_best-simplify-6 (- (- a c) b) (- (- a b) c))
                 (rational_best-simplify-7 (+ a (+ b c)) (+ b (+ a c)))
                 (rational_best-simplify-8 (+ b (+ a c)) (+ a (+ b c)))
                 (rational_best-simplify-9 (- (+ a b) c) (+ b (- a c)))
                 (rational_best-simplify-10 (* a (- b c)) (* (neg a) (- c b)))
                 (rational_best-simplify-11 (* (neg a) (- c b)) (* a (- b c)))
                 (rational_best-simplify-12 (+ a (- b (+ a c))) (- b c))
                 (rational_best-simplify-13 (- (* a b) (* b c)) (* b (- a c)))
                 (rational_best-simplify-14 (* b (- a c)) (- (* a b) (* b c)))
                 (rational_best-simplify-15 (+ (* a b) (* b c)) (* b (+ a c)))
                 (rational_best-simplify-16 (* b (+ a c)) (+ (* a b) (* b c)))
                 (rational_best-simplify-17 (* a (* b (/ c a))) (* a (* c (/ b a))))
                 (rational_best-simplify-18 (* a (* c (/ b a))) (* a (* b (/ c a))))
                 (rational_best-simplify-19 (* a b) (* b a))
                 (rational_best-simplify-20 (* b a) (* a b))
                 (rational_best-simplify-21 (+ a b) (+ b a))
                 (rational_best-simplify-22 (+ b a) (+ a b))
                 (rational_best-simplify-23 (fabs (- a b)) (fabs (- b a)))
                 (rational_best-simplify-24 (fabs (- b a)) (fabs (- a b)))
                 (rational_best-simplify-25 (fabs (* a b)) (* (fabs a) (fabs b)))
                 (rational_best-simplify-26 (* (fabs a) (fabs b)) (fabs (* a b)))
                 (rational_best-simplify-27 (* a (* b (/ a a))) (* a b))
                 (rational_best-simplify-28 (/ (* a b) (/ a a)) (* a b))
                 (rational_best-simplify-29 (/ (- a b) (- b a)) (/ (- b a) (- a b)))
                 (rational_best-simplify-30 (/ (- b a) (- a b)) (/ (- a b) (- b a)))
                 (rational_best-simplify-31 (/ (- a b) (- a b)) (/ (- b a) (- b a)))
                 (rational_best-simplify-32 (/ (- b a) (- b a)) (/ (- a b) (- a b)))
                 (rational_best-simplify-33 (- (* a a) (* b b)) (* (- a b) (+ a b)))
                 (rational_best-simplify-34 (* (- a b) (+ a b)) (- (* a a) (* b b)))
                 (rational_best-simplify-35 (/ 0 (- a b)) (/ 0 (- b a)))
                 (rational_best-simplify-36 (/ 0 (- b a)) (/ 0 (- a b)))
                 (rational_best-simplify-37 (* a (* b (/ 0 a))) 0)
                 (rational_best-simplify-38 (* (/ 0 a) (/ a b)) (* (/ 0 a) (/ 0 b)))
                 (rational_best-simplify-39 (* (/ 0 a) (/ 0 b)) (* (/ 0 a) (/ a b)))
                 (rational_best-simplify-40 (* (/ 0 a) (/ a b)) (* (/ 0 b) (/ b a)))
                 (rational_best-simplify-41 (* (/ 0 b) (/ b a)) (* (/ 0 a) (/ a b)))
                 (rational_best-simplify-42 (fabs a) (fabs (fabs a)))
                 (rational_best-simplify-43 (fabs (fabs a)) (fabs a))
                 (rational_best-simplify-44 (fabs (* a a)) (* a a))
                 (rational_best-simplify-45 (* a a) (fabs (* a a)))
                 (rational_best-simplify-46 (/ a (fabs a)) (/ (fabs a) a))
                 (rational_best-simplify-47 (/ (fabs a) a) (/ a (fabs a)))
                 (rational_best-simplify-48 (/ a a) (/ (fabs a) (fabs a)))
                 (rational_best-simplify-49 (/ (fabs a) (fabs a)) (/ a a))
                 (rational_best-simplify-50 (/ (neg a) (fabs a)) (/ (fabs a) (neg a)))
                 (rational_best-simplify-51 (/ (fabs a) (neg a)) (/ (neg a) (fabs a)))
                 (rational_best-simplify-52 (/ a a) (/ (* a a) (* a a)))
                 (rational_best-simplify-53 (/ (* a a) (* a a)) (/ a a))
                 (rational_best-simplify-54 (/ a a) (/ (+ a a) (+ a a)))
                 (rational_best-simplify-55 (/ (+ a a) (+ a a)) (/ a a))
                 (rational_best-simplify-56 (* a 1) a)
                 (rational_best-simplify-57 (- a 0) a)
                 (rational_best-simplify-58 (+ a 0) a)
                 (rational_best-simplify-59 (/ a 1) a)
                 (rational_best-simplify-60 (- a a) 0)
                 (rational_best-simplify-61 (neg a) (* a -1))
                 (rational_best-simplify-62 (* a -1) (neg a))
                 (rational_best-simplify-63 (neg a) (- 0 a))
                 (rational_best-simplify-64 (- 0 a) (neg a))
                 (rational_best-simplify-65 (neg a) (/ a -1))
                 (rational_best-simplify-66 (/ a -1) (neg a))
                 (rational_best-simplify-67 (fabs (+ a a)) (* (fabs a) 2))
                 (rational_best-simplify-68 (* (fabs a) 2) (fabs (+ a a)))
                 (rational_best-simplify-69 (/ (* a a) a) (+ a (/ 0 a)))
                 (rational_best-simplify-70 (+ a (/ 0 a)) (/ (* a a) a))
                 (rational_best-simplify-71 (/ (* a a) (neg a)) (- (/ 0 a) a))
                 (rational_best-simplify-72 (- (/ 0 a) a) (/ (* a a) (neg a)))
                 (rational_best-simplify-73 (/ (* a a) (fabs a)) (+ (/ 0 a) (fabs a)))
                 (rational_best-simplify-74 (+ (/ 0 a) (fabs a)) (/ (* a a) (fabs a)))
                 (rational_best-simplify-75 (* a 0) 0)
                 (rational_best-simplify-76 (- a 1) (+ a -1))
                 (rational_best-simplify-77 (+ a -1) (- a 1))
                 (rational_best-simplify-78 (- a -1) (+ a 1))
                 (rational_best-simplify-79 (+ a 1) (- a -1))
                 (rational_best-simplify-80 (/ 0 a) (/ 0 (fabs a)))
                 (rational_best-simplify-81 (/ 0 (fabs a)) (/ 0 a))
                 (rational_best-simplify-82 (* a (/ 0 a)) 0)
                 (rational_best-simplify-83 (/ 0 a) (/ 0 (+ a a)))
                 (rational_best-simplify-84 (/ 0 (+ a a)) (/ 0 a))
                 (rational_best-simplify-85 (/ 0 a) (/ 0 (* a a)))
                 (rational_best-simplify-86 (/ 0 (* a a)) (/ 0 a))
                 (rational_best-simplify-87 (/ (/ 0 a) a) (/ (/ 0 a) (neg a)))
                 (rational_best-simplify-88 (/ (/ 0 a) (neg a)) (/ (/ 0 a) a))
                 (rational_best-simplify-89 (/ (/ 0 a) a) (/ (/ 0 a) (fabs a)))
                 (rational_best-simplify-90 (/ (/ 0 a) (fabs a)) (/ (/ 0 a) a))
                 (rational_best-simplify-91 (/ (/ 0 a) a) (/ (/ 0 a) (+ a a)))
                 (rational_best-simplify-92 (/ (/ 0 a) (+ a a)) (/ (/ 0 a) a))
                 (rational_best-simplify-93 (/ (/ 0 a) a) (/ (/ 0 a) (* a a)))
                 (rational_best-simplify-94 (/ (/ 0 a) (* a a)) (/ (/ 0 a) a))
                 (rational_best-simplify-95 (/ (+ a 1) a) (* (+ a 1) (/ 1 a)))
                 (rational_best-simplify-96 (* (+ a 1) (/ 1 a)) (/ (+ a 1) a))
                 (rational_best-simplify-97 (- (/ 0 a) (/ a a)) (* a (/ -1 a)))
                 (rational_best-simplify-98 (* a (/ -1 a)) (- (/ 0 a) (/ a a)))
                 (rational_best-simplify-99 (- (/ a a) (/ 0 a)) (* a (/ 1 a)))
                 (rational_best-simplify-100 (* a (/ 1 a)) (- (/ a a) (/ 0 a)))
                 (rational_best-simplify-101 (/ (- 1 a) a) (* (- 1 a) (/ 1 a)))
                 (rational_best-simplify-102 (* (- 1 a) (/ 1 a)) (/ (- 1 a) a))
                 (rational_best-simplify-103 (/ (+ a -1) a) (* (- 1 a) (/ -1 a)))
                 (rational_best-simplify-104 (* (- 1 a) (/ -1 a)) (/ (+ a -1) a))
                 (rational_best-simplify-105 (/ (- -1 a) a) (* (/ -1 a) (+ a 1)))
                 (rational_best-simplify-106 (* (/ -1 a) (+ a 1)) (/ (- -1 a) a))
                 (rational_best-simplify-107 (+ b (- a c)) (- (+ a b) c))
                 (rational_best-simplify-108 (* a b) (* a (* b (/ a a))))
                 (rational_best-simplify-109 (* a b) (/ (* a b) (/ a a))))

(define-ruleset* special-numerical-reduce
                 (numerics simplify)
                 #:type ((x real) (y real) (z real))
                 (expm1-def (- (exp x) 1) (expm1 x))
                 (log1p-def (log (+ 1 x)) (log1p x))
                 (log1p-expm1 (log1p (expm1 x)) x)
                 (expm1-log1p (expm1 (log1p x)) x)
                 (hypot-def (sqrt (+ (* x x) (* y y))) (hypot x y))
                 (hypot-1-def (sqrt (+ 1 (* y y))) (hypot 1 y))
                 (fma-def (+ (* x y) z) (fma x y z))
                 (fma-neg (- (* x y) z) (fma x y (neg z)))
                 (fma-udef (fma x y z) (+ (* x y) z)))

(define-ruleset* special-numerical-expand
                 (numerics)
                 #:type ((x real) (y real))
                 (expm1-udef (expm1 x) (- (exp x) 1))
                 (log1p-udef (log1p x) (log (+ 1 x)))
                 (log1p-expm1-u x (log1p (expm1 x)))
                 (expm1-log1p-u x (expm1 (log1p x)))
                 (hypot-udef (hypot x y) (sqrt (+ (* x x) (* y y)))))

(define-ruleset* numerics-papers
                 (numerics)
                 #:type ((a real) (b real) (c real) (d real))
                 (prod-diff (- (* a b) (* c d))
                            (+ (fma a b (neg (* d c))) (fma (neg d) c (* d c)))))

(define (expansive-rule-fix!)
  (define ops (mutable-set))
  (define (letter-at idx)
    (string->symbol (string (integer->char (+ idx 97)))))
  (define (ops-in-expr expr)
    (let loop ([expr expr])
      (match expr
        [(list op arg args ...)
         (set-add! ops op)
         (for-each loop (cons arg args))]
        [_ (void)])))
  (for ([rs (in-list (*rulesets*))])
    (match-define (list rules groups types) rs)
    (for ([r (in-list rules)])
      (ops-in-expr (rule-input r))
      (ops-in-expr (rule-output r))))
  (define ops*
    (reap (sow)
          (for ([op (in-set ops)])
            (unless (equal? op 'if)
              (when (equal? (real-operator-info op 'otype) 'real)
                (sow op))))))
  (register-ruleset*! 'oliver-expand
                      '(arithmetic)
                      '((a . real) (b . real) (c . real))
                      (for/list ([op (in-list ops*)]
                                 [i (in-naturals)])
                        (define len (length (real-operator-info op 'itype)))
                        (define lhs
                          (cons op
                                (for/list ([i (in-range len)])
                                  (letter-at i))))
                        (list (string->symbol (format "oliver-~a" i)) lhs (list '+ lhs 0)))))

(expansive-rule-fix!)
