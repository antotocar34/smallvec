#![allow(dead_code)]
use std::mem::{ManuallyDrop, MaybeUninit};
use std::ops::{Deref, IndexMut};

// Challenge: Implement a stack-allocated SmallVec<T, const N: usize>
//
// You’ll build a tiny Vec-like container that:
//
// Stores elements on the stack (no heap allocation)
//
// Manages uninitialized memory manually
//
// Uses a Drop impl to correctly destroy only the initialized elements
//
// Is generic over T and const N: usize

// What must be true about t?
// T: Sized

// Ok let's think about this without cheating...
//
// 1. so it's stack allocated..., meaning what?
//    Meaning that the whole thing is allocated on the stack
//    But what does it mean for something in rust to be allocated on the stack?
//    Well it means that it's size is known at compile time for one
//    hence T, const N => T is Sized and also N is known at compile time, so the compiler can know
//    that you must allocate N*sizeof(T) on the stack.

// What is const N here? a const generic I assume
// Ok it's a value known at compile time


// So MaybeUninit is what...
// It is a possibly unitialized object in memory (the stack)
// Needed because the Rust compiler needs every object in the program
// to be non-null, aligned


// Exercise 1
pub fn maybe_uninit_sandbox() {
    let mut slot: MaybeUninit<i32> = MaybeUninit::uninit(); // Tell compiler, this is a range of bytes that are garbage for now but have the size/alignment of i32

    slot.write(42); // Write '42' into the uninitialized bytes

    let x = unsafe { slot.assume_init() }; // ok I promise I filled those bytes correctly, please assume x is an i32


    println!("{}", x)
}

// Exercise 2
pub struct OneSlot<T> {
    full: bool,
    data: MaybeUninit<T>,
}

impl<T> OneSlot<T> {
    pub fn new() -> Self {
        Self {
            full: false,
            data: MaybeUninit::uninit(),
        }
    }

    pub fn write(&mut self, value: T) {
        self.data.write(value);
        self.full = true;
    }

    pub fn get(&self) -> Option<&T> {
        if !self.full { None } else {
            // SAFETY: full is true and therefore it's been populated
            let data = unsafe { self.data.assume_init_ref() };
            Some(data)
        }
    }

    pub fn get_mut(&mut self) -> Option<&mut T> {
        if !self.full { None } else {
            // SAFETY: full is true and therefore it's been populated
            let data = unsafe { self.data.assume_init_mut() };
            Some(data)
        }
    }
}

// Exercise 3
pub struct PartialArray<T, const N: usize> {
    len: usize,
    data: [MaybeUninit<T>; N],
}

impl<T, const N: usize> PartialArray<T, N> {
    pub fn new() -> Self {
        Self {
            len: 0,
            //
            // data: [MaybeUninit::uninit(); N ]  // <= FAILS: MaybeUninit<T> does not implement the Copy trait
                                                  // Maybe I should constrain T to contain the Copy trait? Not sure if this makes sense
            data: [const { MaybeUninit::uninit() }; N ] // <= SUCCEEDS: but not sure if this is sensible at all
                                                        // This is telling rust, if PartialArray<T, N>::new is called anywhere in the program
                                                        // have MaybeUninit as a known (static?) value at compile time?

            // data: unsafe { std::mem::MaybeUninit::<[MaybeUninit<T>; N]>::uninit().assume_init() } // <= SUCCEEDS: Even less sure if this is sensible, infact pretty sure it's not
        }
    }

    pub fn push(&mut self, value: T) -> Result<(), T> {
        if self.len == N {
            return Err(value);
        }
        self.data[self.len].write(value);
        self.len += 1;
        Ok(())
    }
}

impl<T, const N: usize> Drop for PartialArray<T, N> {
        fn drop(&mut self) {
            for i in 0..self.len {
                unsafe { self.data[i].as_mut_ptr().drop_in_place() };
            }
        }
    }


// Exercise 4 Implement the whole thing!
pub struct SmallVec<T, const N: usize> {
    len: usize, // Current initialized stuff
    data: [MaybeUninit<T>; N], // data up to capacity
}


impl<T, const N: usize> SmallVec<T, N> {
    pub fn new() -> Self {
        Self {
            len: 0,
            data: [ const { MaybeUninit::uninit() }; N]
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn capacity(&self) -> usize {
        N
    }

    pub fn push(&mut self, value: T){
        assert!(self.len() != self.capacity());

        let uninitialized_entry = &mut self.data[self.len()];
        uninitialized_entry.write(value);
        unsafe { uninitialized_entry.assume_init_mut() } ;

        self.len += 1
    }

    pub fn try_push(&mut self, value: T) -> Result<(), String> {
        if self.len() == self.capacity() {
            Err("vector over capacity".to_owned())
        } else {
            let uninitialized_entry = &mut self.data[self.len()];
            uninitialized_entry.write(value);
            self.len += 1;
            Ok(())
        }
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.len() == 0 { None } else {
            self.len -= 1;
            let val = unsafe { self.data[self.len()].assume_init_read() };
            Some(val)
        }
    }

    pub fn get(&self, index: usize) -> Option<&T> {
        if index >= self.len() { None } else {
            Some(unsafe { self.data[index].assume_init_ref() })
        }
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        if index >= self.len() { None } else {
            Some(unsafe { self.data[index].assume_init_mut() })
        }
    }
}

impl<T, const N: usize> Drop for SmallVec<T, N> {
    fn drop(&mut self) {
        for i in 0..self.len() {
            // SAFETY: everything up to self.len (exclusive) has been initialized by definition
            unsafe { self.data[i].as_mut_ptr().drop_in_place() }
        }
    }
}


impl<T, const N: usize> Deref for SmallVec<T, N> {
    type Target = [T];
    fn deref(&self) -> &Self::Target {
        let array_ptr = self.data.as_ptr() as *const T;
        unsafe {
            std::slice::from_raw_parts(array_ptr, self.len)
        }
    }
}

impl<T, const N: usize> std::ops::DerefMut for SmallVec<T, N> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        let array_ptr = self.data.as_mut_ptr() as *mut T;
        unsafe {
            std::slice::from_raw_parts_mut(array_ptr, self.len)
        }
    }
}

impl<T, const N: usize> std::ops::Index<usize> for SmallVec<T, N> {

    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        self.get(index).unwrap()
    }
}

pub struct IntoIter<T, const N: usize> {
    small_vec: std::mem::ManuallyDrop<SmallVec<T, N>>,
    current_idx: usize
}

impl<T, const N: usize> Iterator for IntoIter<T, N> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current_idx >= self.small_vec.len() {
            None
        } else {
            let out = unsafe { self.small_vec.data[self.current_idx].assume_init_read() };
            self.current_idx += 1;
            Some(out)
        }
    }
}

impl<T, const N: usize> Drop for IntoIter<T, N> {
    fn drop(&mut self) {
        for i in self.current_idx..self.small_vec.len {
            unsafe { self.small_vec.data[i].as_mut_ptr().drop_in_place() }
        }
    }
}

impl<T, const N: usize> IntoIterator for SmallVec<T, N> {
    type Item = T;

    type IntoIter = IntoIter<T, N>;

    fn into_iter(self) -> Self::IntoIter {
        IntoIter {
            current_idx: 0,
            small_vec: ManuallyDrop::new(self)
        }
    }

}

impl<T, const N: usize> IndexMut<usize> for SmallVec<T,N> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        self.get_mut(index).unwrap()
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maybe_uninit_sandbox;

    #[test]
    fn test_maybe_uninit_sandbox() {
        maybe_uninit_sandbox()
    }

    #[derive(Debug)]
    struct Droppy(&'static str);

    impl Drop for Droppy {
        fn drop(&mut self) {
            println!("Dropping {}", self.0);
        }
    }

    #[test]
    pub fn test_partial_array() {
        let mut arr: PartialArray<Droppy, 4> = PartialArray::new();
        arr.push(Droppy("a")).unwrap();
        arr.push(Droppy("b")).unwrap();
        arr.push(Droppy("c")).unwrap();
        // when test_partial_array returns, you should see 3 drops.
    }
}

#[cfg(test)]
mod tests_iterator {
    use super::*;
    use std::rc::Rc;
    use std::cell::Cell;

    // A helper to track if drops happen correctly
    struct DropTracker {
        id: i32,
        drop_count: Rc<Cell<usize>>,
    }

    impl Drop for DropTracker {
        fn drop(&mut self) {
            let count = self.drop_count.get();
            self.drop_count.set(count + 1);
        }
    }

    #[test]
    fn test_push_pop_deref() {
        let mut vec: SmallVec<i32, 10> = SmallVec::new();

        vec.push(10);
        vec.push(20);
        vec.push(30);

        assert_eq!(vec.len(), 3);
        assert_eq!(vec[0], 10); // Uses Deref
        assert_eq!(vec[1], 20);

        // Test Mutable Deref
        vec[1] = 99;
        assert_eq!(vec[1], 99);

        assert_eq!(vec.pop(), Some(30));
        assert_eq!(vec.pop(), Some(99));
        assert_eq!(vec.len(), 1);
    }
    #[test]
    fn test_drop_cleanup() {
        let counter = Rc::new(Cell::new(0));

        {
            let mut vec: SmallVec<DropTracker, 5> = SmallVec::new();
            vec.push(DropTracker { id: 1, drop_count: counter.clone() });
            vec.push(DropTracker { id: 2, drop_count: counter.clone() });
            // vec goes out of scope here
        }

        // Expect 2 drops
        assert_eq!(counter.get(), 2);
    }

    #[test]
    fn test_into_iter_full() {
        let counter = Rc::new(Cell::new(0));

        let mut vec: SmallVec<DropTracker, 5> = SmallVec::new();
        vec.push(DropTracker { id: 1, drop_count: counter.clone() });
        vec.push(DropTracker { id: 2, drop_count: counter.clone() });

        // Convert to iterator
        let iter = vec.into_iter();

        // Consume iterator
        for item in iter {
            println!("Consuming {}", item.id);
            // item drops here at end of loop iteration
        }

        // Should be 2 drops total
        assert_eq!(counter.get(), 2);
    }
    #[test]
    fn test_into_iter_partial() {
        let counter = Rc::new(Cell::new(0));
        let mut vec: SmallVec<DropTracker, 10> = SmallVec::new();

        // Push 4 items
        for i in 0..4 {
            vec.push(DropTracker { id: i, drop_count: counter.clone() });
        }

        let mut iter = vec.into_iter();

        // Only consume the first 2
        assert_eq!(iter.next().unwrap().id, 0);
        assert_eq!(iter.next().unwrap().id, 1);

        // Drop the iterator explicitly (or let it go out of scope)
        drop(iter);

        // Total drops should be 4.
        // 2 were dropped by us calling next() and discarding the result.
        // 2 were dropped by the iterator when it died.
        assert_eq!(counter.get(), 4);
    }
    #[test]
    fn test_zero_capacity() {
        let mut vec: SmallVec<i32, 0> = SmallVec::new();
        assert_eq!(vec.len(), 0);

        // This should NOT panic (if Deref is correct)
        let slice: &[i32] = &vec;
        assert!(slice.is_empty());

        // This should fail gracefully
        assert!(vec.try_push(1).is_err());
    }
}

